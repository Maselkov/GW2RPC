//! Writes to `gw2rpc.log` next to the program.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_SIZE: u64 = 2 * 1024 * 1024;

static FILE: OnceLock<Mutex<File>> = OnceLock::new();
static IS_DEBUG: AtomicBool = AtomicBool::new(false);

/// Starts a new file if the old one has become too long.
pub fn start(path: &Path, is_debug: bool) {
    IS_DEBUG.store(is_debug, Ordering::Relaxed);
    let is_too_long = path.metadata().is_ok_and(|metadata| metadata.len() > MAX_SIZE);
    let file = OpenOptions::new().create(true).write(true).append(!is_too_long).truncate(is_too_long).open(path);
    if let Ok(file) = file {
        let _ = FILE.set(Mutex::new(file));
    }
}

pub fn is_debug() -> bool {
    IS_DEBUG.load(Ordering::Relaxed)
}

pub fn write(message: std::fmt::Arguments) {
    if let Some(file) = FILE.get() {
        let time = crate::announcer::iso_time(now());
        let mut file = file.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = writeln!(file, "{time} {message}");
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

#[macro_export]
macro_rules! log {
    ($($argument:tt)*) => { $crate::logging::write(format_args!($($argument)*)) };
}

/// Only written with `LogLevel = debug`.
#[macro_export]
macro_rules! debug {
    ($($argument:tt)*) => { if $crate::logging::is_debug() { $crate::log!($($argument)*) } };
}
