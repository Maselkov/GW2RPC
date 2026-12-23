//! Connects the presence to Nexus' life cycle.

use crate::options;
use gw2rpc_core::{
    Client,
    discord::{DiscordClient, pipe},
    game::{GameSnapshot, Group, GroupKind, Position},
    http::HttpClient,
    mumble::Identity,
    settings::Settings,
    updater::{Status, Updater},
};
use nexus::{
    AddonFlags, UpdateProvider,
    data_link::{NexusLink, get_mumble_link},
    gui::{RenderType, register_render, render},
    paths::get_addon_dir,
    rtapi::{GroupType, RealTimeApi},
};
use std::{
    io,
    os::windows::io::AsRawHandle,
    path::PathBuf,
    sync::{
        Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::HANDLE, System::IO::CancelSynchronousIo};

const NAME: &str = "GW2RPC";
const CLIENT: Client = Client {
    name: "GW2RPC for Nexus",
    user_agent: concat!("GW2RPC-Nexus/", env!("CARGO_PKG_VERSION")),
};
const UPDATE_INTERVAL: Duration = Duration::from_secs(1);
/// How long unloading may take longer to remove the player from the live map.
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(1);

nexus::export! {
    name: "GW2RPC",
    signature: -0x47573252, // "GW2R". Addons that are not hosted by Raidcore use a negative one.
    load,
    unload,
    flags: AddonFlags::None,
    provider: UpdateProvider::GitHub,
    // Only has releases of this addon. Nexus picks the highest version, which would be the
    // standalone client in the main repository.
    update_link: "https://github.com/Maselkov/GW2RPC-Nexus",
}

/// What the options, the worker and Nexus' callbacks share.
struct Shared {
    settings: Settings,
    settings_path: Option<PathBuf>,
    status: Status,
    worker: Option<Worker>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

fn shared() -> MutexGuard<'static, Option<Shared>> {
    SHARED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn settings() -> Settings {
    shared()
        .as_ref()
        .map(|shared| shared.settings.clone())
        .unwrap_or_default()
}

pub fn status() -> Status {
    shared()
        .as_ref()
        .map(|shared| shared.status)
        .unwrap_or_default()
}

/// Applies the settings right away and saves them. Returns those that are used from now on, which
/// can differ if another game has changed some as well.
pub fn change_settings(settings: &Settings) -> Settings {
    let Some(shared) = &mut *shared() else {
        return settings.clone();
    };

    let saved = shared
        .settings_path
        .as_ref()
        .map(|path| settings.save_changes(&shared.settings, path));

    shared.settings = match saved {
        Some(Ok(saved)) => saved,
        Some(Err(e)) => {
            log::warn!("Could not save the settings: {e}");
            settings.clone()
        }
        None => settings.clone(),
    };
    shared.settings.clone()
}

fn load() {
    // The web request library logs URLs and headers, which can contain secrets, below this level.
    log::set_max_level(log::LevelFilter::Info);

    let settings_path = get_addon_dir(NAME)
        .inspect_err(|e| log::warn!("The settings cannot be saved, there is no folder: {e}"))
        .ok()
        .map(|folder| folder.join("settings.json"));

    let settings = settings_path
        .as_deref()
        .map(Settings::load)
        .transpose()
        .unwrap_or_else(|e| {
            log::warn!("Could not read the settings, using the defaults: {e}");
            None
        })
        .unwrap_or_default();

    let worker = Worker::start()
        .inspect_err(|e| log::error!("Could not start: {e}"))
        .ok();

    *shared() = Some(Shared {
        settings,
        settings_path,
        status: Status::default(),
        worker,
    });

    register_render(RenderType::OptionsRender, render!(options::render)).revert_on_unload();
}

fn unload() {
    // Released before waiting, because the worker uses it as well.
    let shared = shared().take();

    if let Some(shared) = shared
        && let Some(worker) = shared.worker
    {
        // The status alone is not enough. The first position may be on its way right now.
        worker.stop(shared.settings.share_position || shared.status.is_sharing);
    }
}

/// The thread that does all the work, so that the game never waits for the network.
struct Worker {
    thread: JoinHandle<()>,
    http: HttpClient,
    stop: Sender<()>,
}

impl Worker {
    fn start() -> io::Result<Self> {
        let (stop, stopped) = channel();

        let http = HttpClient::new(CLIENT.user_agent);
        let thread = thread::Builder::new().name(NAME.into()).spawn({
            let http = http.clone();
            move || Self::run(http, &stopped)
        })?;

        Ok(Self { thread, http, stop })
    }

    /// Waits for the thread to end. If it outlived the addon, it would crash the game.
    /// `is_sharing` gives it a moment to say goodbye to the live map, which otherwise only
    /// forgets the player after a while.
    fn stop(self, is_sharing: bool) {
        drop(self.stop);

        let started_at = Instant::now();
        while is_sharing && !self.thread.is_finished() && started_at.elapsed() < GOODBYE_TIMEOUT {
            thread::sleep(Duration::from_millis(10));
        }

        self.http.shut_down();

        while !self.thread.is_finished() {
            // SAFETY: the handle stays open as long as `self.thread` exists.
            // This fails if the thread is not reading or writing, which is fine.
            let _ = unsafe { CancelSynchronousIo(HANDLE(self.thread.as_raw_handle())) };
            thread::sleep(Duration::from_millis(10));
        }

        let _ = self.thread.join();
    }

    fn run(http: HttpClient, stopped: &Receiver<()>) {
        let discord = DiscordClient::new(Box::new(pipe::connect));
        let mut updater = Updater::new(CLIENT, Box::new(http), discord);

        while stopped.recv_timeout(UPDATE_INTERVAL) == Err(RecvTimeoutError::Timeout) {
            // An unreadable identity was being written at this moment. The next one will do.
            let Ok(game) = capture_game() else {
                continue;
            };

            let status = updater.update(game.as_ref(), &settings());

            if let Some(shared) = &mut *shared() {
                shared.status = status;
            }
        }

        updater.hide();
    }
}

/// Reads the state of the game. It is empty in character selection and loading screens.
///
/// The bindings' own type for the identity rejects values it does not know, such as the race of
/// jade bots.
fn capture_game() -> io::Result<Option<GameSnapshot>> {
    let is_in_game = NexusLink::read().is_some_and(|link| link.is_gameplay);

    let Some(mumble) = get_mumble_link().filter(|_| is_in_game) else {
        return Ok(None);
    };

    let identity = mumble.read_identity_string();
    let identity = Identity::parse(&identity.to_string_lossy())?;

    if identity.name.is_empty() {
        return Ok(None);
    }

    // SAFETY: Nexus keeps the data valid. The mount is read as a plain number, because the
    // bindings' enum must never hold a mount it does not know.
    let mount = unsafe {
        (&raw const (*mumble.as_ptr()).context.mount_index)
            .cast::<u8>()
            .read_volatile()
    };

    let ui_state = mumble.read_ui_state();
    let [x, y, z] = mumble.read_avatar().position.map(f64::from);

    Ok(Some(GameSnapshot {
        character_name: identity.name,
        map_id: mumble.read_map_id() as i32,
        race_id: identity.race,
        profession_id: identity.profession,
        specialization_id: identity.spec,
        mount_id: mount.into(),
        is_commander: identity.commander,
        is_in_combat: ui_state.contains(nexus::data_link::mumble::UiState::IS_IN_COMBAT),
        // Mumble Link's vertical axis is Y.
        position: Position {
            east: x,
            north: z,
            height: y,
        },
        group: capture_group(),
    }))
}

/// Reads the party or squad. Only the optional addon RealTime API knows it.
fn capture_group() -> Option<Group> {
    let group = RealTimeApi::get()?.read_group()?;

    let kind = match group.group_type.ok()? {
        GroupType::None => return None,
        GroupType::Party => GroupKind::Party,
        GroupType::RaidSquad => GroupKind::RaidSquad,
        GroupType::Squad => GroupKind::Squad,
    };

    Some(Group {
        kind,
        size: group.group_member_count,
    })
}
