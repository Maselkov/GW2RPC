//! Shows your Guild Wars 2 status on Discord. Runs in the system tray.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Everything apart from the parts for Windows can also be tested elsewhere.
#![cfg_attr(not(windows), allow(dead_code))]

mod announcer;
#[cfg(windows)]
mod app;
mod config;
mod discord;
mod game;
mod gw2api;
mod http;
mod live_map;
mod locale;
mod logging;
mod presence;
mod registry;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() {
    tray::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("GW2RPC only runs on Windows.");
}
