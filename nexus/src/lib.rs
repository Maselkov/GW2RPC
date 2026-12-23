//! GW2RPC as an addon for Raidcore Nexus: shows on Discord what you are up to in Guild Wars 2.
//!
//! Only `addon` and `options` depend on Nexus. Everything else also compiles, and is tested, on
//! other systems.

#![cfg_attr(not(windows), allow(dead_code))]

mod announcer;
mod api;
mod discord;
mod game;
mod http;
mod localization;
mod presence;
mod registry;
mod settings;
mod transport;
mod updater;

#[cfg(windows)]
mod addon;
#[cfg(windows)]
mod options;

#[cfg(test)]
mod test_data;
