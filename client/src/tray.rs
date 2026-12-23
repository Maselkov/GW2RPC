//! The icon in the system tray, and the start and end of the program.

use crate::app::{App, CLIENT};
use crate::config::{ConfigFile, Switch};
use crate::logging;
use crate::version::is_newer;
use crate::windows::{SingleInstance, ask, open_in_browser, show_error, show_info};
use gw2rpc_core::http::{Http, HttpClient};
use gw2rpc_core::localization::Localizer;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIconBuilder};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, TranslateMessage,
};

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
    let Some(_instance) = SingleInstance::acquire() else {
        return;
    };

    let folder = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
        .unwrap_or_default();
    let file = ConfigFile::new(folder.join("config.ini"));
    let config = file.load();
    logging::start(&folder.join("gw2rpc.log"), config.debug);
    log::info!("GW2RPC {} started", env!("CARGO_PKG_VERSION"));

    std::panic::set_hook(Box::new(|info| {
        log::error!("GW2RPC has crashed: {info}");
        show_error(
            "GW2 Rich Presence has crashed.\nPlease check gw2rpc.log and report this to the author!",
        );
        std::process::exit(1);
    }));

    let text = Localizer::new(config.settings.language);
    let closes_with_game = config.close_with_game;
    let config = Arc::new(Mutex::new(config));
    let http = HttpClient::new(CLIENT.user_agent);

    let app = App::start(http.clone(), config.clone(), move || {
        if closes_with_game {
            log::info!("Exiting together with the game");
            std::process::exit(0);
        }
    });
    std::thread::spawn({
        let (http, text) = (http.clone(), Localizer::new(text.language));
        move || check_for_updates(&http, &text)
    });

    let label = |id: &str| text.get(id).trim_end_matches([':', ' ']).to_owned();
    let check = |id: &str, switch| {
        let is_on = *config.lock().unwrap().switch(switch);
        CheckMenuItem::new(label(id), true, is_on, None)
    };
    let about = MenuItem::new(label("About"), true, None);
    let support = MenuItem::new(label("Join support server"), true, None);
    let announce = check("Announce raids:", Switch::AnnounceRaids);
    let share = check(
        "Share in-game position on gw2rpc.info/map:",
        Switch::SharePosition,
    );
    let share_name = check("Show my character name there:", Switch::ShareName);
    let quit = MenuItem::new("Quit", true, None);
    announce.set_enabled(!config.lock().unwrap().settings.webhook_urls().is_empty());
    share_name.set_enabled(share.is_checked());

    let menu = Menu::new();
    let lines = [
        PredefinedMenuItem::separator(),
        PredefinedMenuItem::separator(),
    ];
    let added = menu.append_items(&[
        &about,
        &support,
        &lines[0],
        &announce,
        &share,
        &share_name,
        &lines[1],
        &quit,
    ]);
    let icon = Icon::from_resource(1, None).map_err(|error| error.to_string());
    let tray = icon.and_then(|icon| {
        added.map_err(|error| error.to_string())?;
        let builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(text.get("Guild Wars 2 with Discord"));
        builder
            .with_icon(icon)
            .build()
            .map_err(|error| error.to_string())
    });
    if let Err(error) = &tray {
        log::warn!("Could not create the tray icon: {error}");
    }

    let toggle = |item: &CheckMenuItem, switch| {
        let is_on = item.is_checked();
        *config.lock().unwrap().switch(switch) = is_on;
        if let Err(error) = file.set(switch, is_on) {
            log::warn!("Could not change config.ini: {error}");
            // Otherwise someone could believe that they have turned off sharing for good.
            let problem = format!(
                "Your choice only applies until GW2RPC is closed, because config.ini could not be changed. \
                 Please change it there yourself.\n\n{error}"
            );
            std::thread::spawn(move || show_error(&problem));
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
                log::info!("Exiting");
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

fn open_support(http: HttpClient) {
    std::thread::spawn(move || {
        let answer = http
            .get(SUPPORT_URL, None)
            .ok()
            .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok());
        let invite = answer.and_then(|answer| answer["support"].as_str().map(str::to_owned));
        // Opens nothing but an invitation to Discord, whatever the server answers.
        let invite = invite.filter(|url| url.starts_with("https://discord.gg/"));
        open_in_browser(&invite.unwrap_or_else(|| "https://discord.gg/SSqkNrM".to_owned()));
    });
}

fn check_for_updates(http: &HttpClient, text: &Localizer) {
    let answer = match http.get(BUILD_URL, None) {
        Ok(json) => serde_json::from_str::<serde_json::Value>(&json).unwrap_or_default(),
        Err(error) => return log::warn!("Could not check for updates: {error}"),
    };
    let latest = answer["version"].as_str().unwrap_or_default();
    if !is_newer(latest, env!("CARGO_PKG_VERSION")) {
        return;
    }

    log::info!("Version {latest} is available");
    let question = "There is a new update for GW2 Rich Presence available. Would you like to be taken to the download page now?";
    if ask(text.get(question)) {
        open_in_browser(WEBSITE);
    }
}
