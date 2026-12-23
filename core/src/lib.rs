//! What the standalone client and the Nexus addon of GW2RPC have in common: everything between
//! the state of the game and what others see of it.
//!
//! Nothing here waits longer than needed and web requests can be interrupted, because the addon
//! runs inside the game and has to be able to stop at any time.

pub mod announcer;
pub mod api;
pub mod discord;
pub mod game;
pub mod http;
pub mod live_map;
pub mod localization;
pub mod mumble;
pub mod presence;
pub mod registry;
pub mod settings;
mod transport;
pub mod updater;

#[cfg(test)]
mod test_data;

/// Which program uses the core.
#[derive(Debug, Clone, Copy)]
pub struct Client {
    /// Shown on Discord while no character is in the game.
    pub name: &'static str,
    /// Sent with web requests, such as "GW2RPC-Nexus/0.1.0".
    pub user_agent: &'static str,
}
