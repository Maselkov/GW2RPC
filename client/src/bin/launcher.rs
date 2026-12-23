//! Starts the game together with GW2RPC. Lies in the folder `addons\GW2RPC` of the game.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    use std::process::Command;
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    fn show_error(text: &str) {
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(text), wide("GW2RPC"));
        // SAFETY: Both texts end with a zero and live until the call returns.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            )
        };
    }

    const GAMES: [&str; 2] = ["Gw2-64.exe", "Gw2.exe"];
    let Some(folder) = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|path| path.to_owned()))
    else {
        return;
    };

    let game = folder.ancestors().nth(2).and_then(|root| {
        GAMES
            .iter()
            .map(|name| root.join(name))
            .find(|path| path.is_file())
    });
    match game {
        None => show_error(
            "Guild Wars 2 was not found. Please move the files of GW2RPC into addons\\GW2RPC in the folder of the game.",
        ),
        Some(game) => {
            let mut system = System::new();
            system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            let is_game =
                |name: &std::ffi::OsStr| GAMES.iter().any(|game| name.eq_ignore_ascii_case(game));
            let is_running = system
                .processes()
                .values()
                .any(|process| is_game(process.name()));
            let root = game.parent().unwrap_or(&folder);
            if !is_running && let Err(error) = Command::new(&game).current_dir(root).spawn() {
                show_error(&format!("Guild Wars 2 could not be started: {error}"));
            }
        }
    }

    // Exits by itself if it is already running.
    if let Err(error) = Command::new(folder.join("gw2rpc.exe"))
        .current_dir(&folder)
        .spawn()
    {
        show_error(&format!("gw2rpc.exe could not be started: {error}"));
    }
}

#[cfg(not(windows))]
fn main() {}
