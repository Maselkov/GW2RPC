//! Watches the game in the background and brings Discord, webhooks and the live map up to date.

use crate::announcer::Announcer;
use crate::config::Config;
use crate::discord::Discord;
use crate::game::Snapshot;
use crate::gw2api::{Accounts, Maps};
use crate::http::Http;
use crate::live_map::{LiveMap, Sharing};
use crate::locale::Translator;
use crate::logging::now;
use crate::presence::{Presence, Scene, Timer};
use crate::registry::Registry;
use crate::windows::{GameProcess, Processes, SharedMemory};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const REGISTRY_URL: &str = "https://gw2rpc.info/api/v2/registry";
const UPDATE_INTERVAL: Duration = Duration::from_millis(500);
const SEARCH_INTERVAL: Duration = Duration::from_secs(5);
/// The game changes its tick with every frame, but not while it loads or shows the characters.
const LOADING_AFTER: Duration = Duration::from_millis(1500);
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(2);

/// What the live map should do. Requests run separately, so that nothing else can delay them.
enum LiveMapTask {
    Share(Sharing),
    /// For example during loading screens.
    Wait,
    Leave,
    Quit,
}

pub struct App {
    live_map: Arc<Mutex<LiveMapTask>>,
    has_left: Mutex<Receiver<()>>,
}

impl App {
    /// `on_game_closed` is called when the last game was closed.
    pub fn start(http: Arc<dyn Http>, config: Arc<Mutex<Config>>, on_game_closed: impl Fn() + Send + 'static) -> Self {
        let live_map = Arc::new(Mutex::new(LiveMapTask::Leave));
        let (report, has_left) = channel();

        std::thread::spawn({
            let (http, task) = (http.clone(), live_map.clone());
            move || {
                let mut live_map = LiveMap::new(http);
                loop {
                    let current = std::mem::replace(&mut *task.lock().unwrap(), LiveMapTask::Wait);
                    match current {
                        LiveMapTask::Share(sharing) => live_map.share(&sharing, now()),
                        LiveMapTask::Wait => {}
                        LiveMapTask::Leave => live_map.leave(now()),
                        LiveMapTask::Quit => {
                            live_map.leave(now());
                            let _ = report.send(());
                            return;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        });

        std::thread::spawn({
            let task = live_map.clone();
            move || Watcher::new(http, config, task).run(on_game_closed)
        });

        Self { live_map, has_left: Mutex::new(has_left) }
    }

    /// Removes the player from the live map before the program ends. Waits only briefly.
    pub fn stop(&self) {
        *self.live_map.lock().unwrap() = LiveMapTask::Quit;
        let _ = self.has_left.lock().unwrap().recv_timeout(GOODBYE_TIMEOUT);
    }
}

struct Game {
    process: GameProcess,
    memory: SharedMemory,
    tick: u32,
    last_change: Option<Instant>,
    found_at: Instant,
}

struct Watcher {
    config: Arc<Mutex<Config>>,
    live_map: Arc<Mutex<LiveMapTask>>,
    registry: Registry,
    text: Translator,
    maps: Maps,
    accounts: Accounts,
    announcer: Announcer,
    timer: Timer,
    discord: Discord,
    processes: Processes,
    games: Vec<Game>,
    /// The process id of the game that had the focus last.
    active: Option<u32>,
}

impl Watcher {
    fn new(http: Arc<dyn Http>, config: Arc<Mutex<Config>>, live_map: Arc<Mutex<LiveMapTask>>) -> Self {
        let registry = http.get(REGISTRY_URL, None).map_err(|error| error.to_string());
        let registry = registry.and_then(|json| Registry::parse(&json).map_err(|error| error.to_string()));
        let registry = registry.unwrap_or_else(|error| {
            crate::log!("Could not load the registry, using the bundled one: {error}");
            Registry::bundled()
        });

        let current = config.lock().unwrap().clone();
        let text = Translator::new(&current.language);
        Self {
            config,
            live_map,
            registry,
            maps: Maps::new(http.clone(), text.api_language),
            text,
            accounts: Accounts::new(http.clone(), current.api_keys),
            announcer: Announcer::new(http),
            timer: Timer::default(),
            discord: Discord::start(),
            processes: Processes::default(),
            games: Vec::new(),
            active: None,
        }
    }

    fn run(mut self, on_game_closed: impl Fn()) {
        let mut next_search = Instant::now();
        loop {
            if Instant::now() >= next_search {
                next_search = Instant::now() + SEARCH_INTERVAL;
                let was_running = !self.games.is_empty();
                self.find_games();
                if was_running && self.games.is_empty() {
                    crate::log!("The game was closed");
                    self.set_live_map(LiveMapTask::Leave);
                    self.discord.show(None);
                    on_game_closed();
                }
            }
            if self.games.is_empty() {
                std::thread::sleep(next_search.saturating_duration_since(Instant::now()));
                continue;
            }
            self.update();
            std::thread::sleep(UPDATE_INTERVAL);
        }
    }

    fn find_games(&mut self) {
        let running = self.processes.games();
        self.games.retain(|game| running.contains(&game.process));
        for process in running {
            if self.games.iter().any(|game| game.process == process) {
                continue;
            }
            match SharedMemory::open(&process.link) {
                Some(memory) => {
                    crate::log!("Found the game with process id {} and link {}", process.id, process.link);
                    self.games.push(Game { process, memory, tick: 0, last_change: None, found_at: Instant::now() });
                }
                None => crate::log!("Could not open the shared memory {}", process.link),
            }
        }
    }

    fn update(&mut self) {
        let config = self.config.lock().unwrap().clone();
        let game = self.read_active_game();

        let Some(game) = game else {
            if self.games.iter().any(|game| game.found_at.elapsed() < LOADING_AFTER) {
                return; // It takes a moment to notice whether the game is loading.
            }
            self.set_live_map(if config.share_position { LiveMapTask::Wait } else { LiveMapTask::Leave });
            self.discord.show(Some(Presence::not_in_game(&self.text)));
            return;
        };

        let map = self.maps.get(game.map, now());
        self.set_live_map(if config.share_position {
            LiveMapTask::Share(Sharing { game: game.clone(), map: map.clone(), shows_name: config.share_name })
        } else {
            LiveMapTask::Leave
        });

        let scene = Scene::describe(&game, &map, &self.registry, &config, &self.text);
        let started_at = self.timer.start_of(&game, scene.encounter.as_deref(), now());
        let account = self.accounts.get(&game.character, now());
        let presence = Presence::in_game(&game, &scene, account, started_at, &self.registry, &config, &self.text);
        self.discord.show(Some(presence));

        self.announcer.update(&game, &map, &scene, &self.registry, &config, &self.text, now());
    }

    /// Reads the game that has the focus, or had it last.
    fn read_active_game(&mut self) -> Option<Snapshot> {
        let mut states = Vec::new();
        for game in &mut self.games {
            let link = game.memory.read();
            if link.tick != game.tick {
                // The first tick only shows what was left over from before.
                game.last_change = (game.tick != 0 || game.last_change.is_some()).then(Instant::now);
                game.tick = link.tick;
            }
            let is_loading = game.last_change.is_none_or(|time| time.elapsed() >= LOADING_AFTER);
            if link.has_focus && !is_loading {
                self.active = Some(game.process.id);
            }
            states.push((game.process.id, link.game.filter(|_| !is_loading)));
        }
        let index = states.iter().position(|(id, _)| Some(*id) == self.active).unwrap_or(0);
        states.into_iter().nth(index)?.1
    }

    fn set_live_map(&self, task: LiveMapTask) {
        let mut current = self.live_map.lock().unwrap();
        if !matches!(*current, LiveMapTask::Quit) {
            *current = task;
        }
    }
}
