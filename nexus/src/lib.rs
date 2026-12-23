//! GW2RPC as an addon for Raidcore Nexus: shows on Discord what you are up to in Guild Wars 2.
//!
//! Only connects the core to Nexus. The bindings for Nexus exist only for Windows, so there is
//! nothing here on other systems.

#[cfg(windows)]
mod addon;
#[cfg(windows)]
mod options;
