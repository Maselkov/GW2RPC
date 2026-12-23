//! Watches the game in the background and keeps the core up to date.

use crate::{
    config::Config,
    windows::{GameProcess, Processes, SharedMemory},
};
use gw2rpc_core::{
    Client,
    discord::{DiscordClient, pipe},
    game::GameSnapshot,
    http::HttpClient,
    updater::Updater,
};
use std::{
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

pub const CLIENT: Client = Client {
    name: concat!("GW2RPC ", env!("CARGO_PKG_VERSION")),
    // In the format of the previous client, so that the statistics of the website stay comparable.
    user_agent: concat!("GW2RPC v", env!("CARGO_PKG_VERSION")),
};

const UPDATE_INTERVAL: Duration = Duration::from_millis(500);
const SEARCH_INTERVAL: Duration = Duration::from_secs(5);
/// The game changes its tick with every frame, but not while it loads or shows the characters.
const LOADING_AFTER: Duration = Duration::from_millis(1500);
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(2);

/// The thread that does all the work, so that the tray menu never waits for the network.
pub struct App {
    stop: Sender<()>,
    has_ended: Receiver<()>,
}

impl App {
    /// `on_game_closed` is called when the last game was closed.
    pub fn start(
        http: HttpClient,
        config: Arc<Mutex<Config>>,
        on_game_closed: impl Fn() + Send + 'static,
    ) -> Self {
        let (stop, stopped) = channel();
        let (end, has_ended) = channel();

        thread::spawn(move || {
            Watcher::new(http, config).run(&stopped, on_game_closed);
            let _ = end.send(());
        });

        Self { stop, has_ended }
    }

    /// Removes everything that others can see before the program ends. Waits only briefly.
    pub fn stop(self) {
        drop(self.stop);
        let _ = self.has_ended.recv_timeout(GOODBYE_TIMEOUT);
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
    updater: Updater,
    processes: Processes,
    games: Vec<Game>,
    /// The process id of the game that had the focus last.
    active: Option<u32>,
}

impl Watcher {
    fn new(http: HttpClient, config: Arc<Mutex<Config>>) -> Self {
        let discord = DiscordClient::new(Box::new(pipe::connect));

        Self {
            config,
            updater: Updater::new(CLIENT, Box::new(http), discord),
            processes: Processes::default(),
            games: Vec::new(),
            active: None,
        }
    }

    fn run(mut self, stopped: &Receiver<()>, on_game_closed: impl Fn()) {
        let mut next_search = Instant::now();
        let mut delay = Duration::ZERO;

        while stopped.recv_timeout(delay) == Err(RecvTimeoutError::Timeout) {
            if Instant::now() >= next_search {
                next_search = Instant::now() + SEARCH_INTERVAL;
                let was_running = !self.games.is_empty();
                self.find_games();

                if was_running && self.games.is_empty() {
                    log::info!("The game was closed");
                    self.updater.hide();
                    on_game_closed();
                }
            }

            if self.games.is_empty() {
                // Tries again if the live map could not be reached before.
                self.updater.hide();
                delay = SEARCH_INTERVAL;
            } else {
                self.update();
                delay = UPDATE_INTERVAL;
            }
        }

        self.updater.hide();
    }

    fn find_games(&mut self) {
        let running = self.processes.games();
        self.games.retain(|game| running.contains(&game.process));

        for process in running {
            if self.games.iter().any(|game| game.process == process) {
                continue;
            }

            let Some(memory) = SharedMemory::open(&process.link) else {
                log::warn!("Could not open the shared memory {}", process.link);
                continue;
            };

            log::info!(
                "Found the game with process id {} and link {}",
                process.id,
                process.link
            );
            self.games.push(Game {
                process,
                memory,
                tick: 0,
                last_change: None,
                found_at: Instant::now(),
            });
        }
    }

    fn update(&mut self) {
        let game = self.read_active_game();

        // It takes a moment to notice whether the game is loading.
        let is_new = |game: &Game| game.found_at.elapsed() < LOADING_AFTER;
        if game.is_none() && self.games.iter().any(is_new) {
            return;
        }

        let settings = self.config.lock().unwrap().settings.clone();
        self.updater.update(game.as_ref(), &settings);
    }

    /// Reads the game that has the focus, or had it last.
    fn read_active_game(&mut self) -> Option<GameSnapshot> {
        let mut states = Vec::new();

        for game in &mut self.games {
            let link = game.memory.read();

            if link.tick != game.tick {
                // The first tick only shows what was left over from before.
                let is_first = game.tick == 0 && game.last_change.is_none();
                game.last_change = (!is_first).then(Instant::now);
                game.tick = link.tick;
            }

            let is_loading = game
                .last_change
                .is_none_or(|time| time.elapsed() >= LOADING_AFTER);

            if link.has_focus && !is_loading {
                self.active = Some(game.process.id);
            }
            states.push((game.process.id, link.game.filter(|_| !is_loading)));
        }

        let index = states
            .iter()
            .position(|(id, _)| Some(*id) == self.active)
            .unwrap_or(0);
        states.into_iter().nth(index)?.1
    }
}
