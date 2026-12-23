//! The icon in the system tray, and the start and end of the program.

use crate::app::App;
use crate::config::{ConfigFile, Switch};
use crate::http::{Http, HttpClient};
use crate::locale::Translator;
use crate::logging;
use crate::windows::{SingleInstance, ask, open_in_browser, show_error, show_info};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};
use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage};

const BUILD_URL: &str = "https://gw2rpc.info/api/v2/build";
const SUPPORT_URL: &str = "https://gw2rpc.info/api/v2/support";
const WEBSITE: &str = "https://gw2rpc.info/";
const ABOUT: &str = concat!(
    "GW2RPC ",
    env!("CARGO_PKG_VERSION"),
    "\n\nhttps://gw2rpc.info\n\nBy Maselkov & N1tR0\nIcons by Zebban\nOriginal website by Penemue\n\
     Translations by Seshu (de), TheRaytheone (es), z0n3g (fr), Komashi (pt-br)\n\n\
     This is a fan project, not affiliated with ArenaNet or Discord."
);

pub fn run() {
    let Some(_instance) = SingleInstance::acquire() else { return };

    let folder = std::env::current_exe().ok().and_then(|path| path.parent().map(PathBuf::from)).unwrap_or_default();
    let file = ConfigFile::new(folder.join("config.ini"));
    let config = file.load();
    logging::start(&folder.join("gw2rpc.log"), config.debug);
    crate::log!("GW2RPC {} started", env!("CARGO_PKG_VERSION"));

    std::panic::set_hook(Box::new(|info| {
        crate::log!("GW2RPC has crashed: {info}");
        show_error("GW2 Rich Presence has crashed.\nPlease check gw2rpc.log and report this to the author!");
        std::process::exit(1);
    }));

    let text = Translator::new(&config.language);
    let closes_with_game = config.close_with_game;
    let config = Arc::new(Mutex::new(config));
    let http: Arc<dyn Http> = Arc::new(HttpClient::new());

    let app = App::start(http.clone(), config.clone(), move || {
        if closes_with_game {
            // Give the live map the time to remove the player.
            std::thread::sleep(std::time::Duration::from_secs(2));
            crate::log!("Exiting together with the game");
            std::process::exit(0);
        }
    });
    std::thread::spawn({
        let (http, text) = (http.clone(), Translator::new(&config.lock().unwrap().language));
        move || check_for_updates(&*http, &text)
    });

    let label = |id: &str| text.get(id).trim_end_matches([':', ' ']).to_owned();
    let check = |id: &str, switch| {
        let is_on = config.lock().unwrap().is_on(switch);
        CheckMenuItem::new(label(id), true, is_on, None)
    };
    let about = MenuItem::new(label("About"), true, None);
    let support = MenuItem::new(label("Join support server"), true, None);
    let announce = check("Announce raids:", Switch::AnnounceRaids);
    let share = check("Share in-game position on gw2rpc.info/map:", Switch::SharePosition);
    let share_name = check("Show my character name there:", Switch::ShareName);
    let quit = MenuItem::new("Quit", true, None);
    announce.set_enabled(!config.lock().unwrap().webhooks.is_empty());
    share_name.set_enabled(share.is_checked());

    let menu = Menu::new();
    let lines = [PredefinedMenuItem::separator(), PredefinedMenuItem::separator()];
    let added = menu.append_items(&[&about, &support, &lines[0], &announce, &share, &share_name, &lines[1], &quit]);
    let icon = Icon::from_resource(1, None).map_err(|error| error.to_string());
    let tray = icon.and_then(|icon| {
        added.map_err(|error| error.to_string())?;
        let builder =
            TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip(text.get("Guild Wars 2 with Discord"));
        builder.with_icon(icon).build().map_err(|error| error.to_string())
    });
    if let Err(error) = &tray {
        crate::log!("Could not create the tray icon: {error}");
    }

    let toggle = |item: &CheckMenuItem, switch| {
        let is_on = item.is_checked();
        let mut config = config.lock().unwrap();
        match switch {
            Switch::AnnounceRaids => config.announce_raids = is_on,
            Switch::SharePosition => config.share_position = is_on,
            Switch::ShareName => config.share_name = is_on,
        }
        if let Err(error) = file.set(switch, is_on) {
            crate::log!("Could not change config.ini: {error}");
        }
    };

    while wait_for_message() {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            let is = |id: &tray_icon::menu::MenuId| event.id == *id;
            if is(about.id()) {
                std::thread::spawn(|| show_info(ABOUT));
            } else if is(support.id()) {
                open_support(http.clone());
            } else if is(announce.id()) {
                toggle(&announce, Switch::AnnounceRaids);
            } else if is(share.id()) {
                toggle(&share, Switch::SharePosition);
                share_name.set_enabled(share.is_checked());
            } else if is(share_name.id()) {
                toggle(&share_name, Switch::ShareName);
            } else if is(quit.id()) {
                drop(tray);
                app.stop();
                crate::log!("Exiting");
                std::process::exit(0);
            }
        }
    }
    app.stop();
}

/// Handles one message of Windows. Returns false when the program should end.
fn wait_for_message() -> bool {
    let mut message = MSG::default();
    // SAFETY: The message is valid during these calls and only used by this thread.
    unsafe {
        if GetMessageW(&mut message, null_mut(), 0, 0) <= 0 {
            return false;
        }
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    true
}

fn open_support(http: Arc<dyn Http>) {
    std::thread::spawn(move || {
        let answer =
            http.get(SUPPORT_URL, None).ok().and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok());
        let invite = answer.and_then(|answer| answer["support"].as_str().map(str::to_owned));
        // Opens nothing but an invitation to Discord, whatever the server answers.
        let invite = invite.filter(|url| url.starts_with("https://discord.gg/"));
        open_in_browser(&invite.unwrap_or_else(|| "https://discord.gg/SSqkNrM".to_owned()));
    });
}

fn check_for_updates(http: &dyn Http, text: &Translator) {
    let answer = match http.get(BUILD_URL, None) {
        Ok(json) => serde_json::from_str::<serde_json::Value>(&json).unwrap_or_default(),
        Err(error) => return crate::log!("Could not check for updates: {error}"),
    };
    // The version is a number like 2.55, as the previous client expects it.
    let current: f64 =
        concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR")).parse().unwrap_or(0.0);
    let Some(latest) = answer["build"].as_f64().filter(|latest| *latest > current) else { return };
    crate::log!("Version {latest} is available");
    let question =
        "There is a new update for GW2 Rich Presence available. Would you like to be taken to the download page now?";
    if ask(text.get(question)) {
        open_in_browser(WEBSITE);
    }
}
