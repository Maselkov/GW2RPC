//! Writes to `gw2rpc.log` next to the program.

use log::{Level, LevelFilter, Log, Metadata, Record};
use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
    sync::{Mutex, PoisonError},
};

const MAX_SIZE: u64 = 2 * 1024 * 1024;

struct Logger(Mutex<File>);

impl Log for Logger {
    /// Only messages of GW2RPC itself. The library for web requests logs addresses and headers,
    /// which can contain API keys and webhooks.
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.target().starts_with("gw2rpc")
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }

        let time = jiff::Timestamp::now().strftime("%Y-%m-%d %H:%M:%SZ");
        let level = match record.level() {
            Level::Error => "Error: ",
            Level::Warn => "Warning: ",
            _ => "",
        };

        let mut file = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = writeln!(file, "{time} {level}{}", record.args());
    }

    fn flush(&self) {}
}

/// Starts a new file if the old one has become too long.
pub fn start(path: &Path, is_debug: bool) {
    let is_too_long = path
        .metadata()
        .is_ok_and(|metadata| metadata.len() > MAX_SIZE);
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(!is_too_long)
        .truncate(is_too_long)
        .open(path);

    if let Ok(file) = file
        && log::set_boxed_logger(Box::new(Logger(Mutex::new(file)))).is_ok()
    {
        log::set_max_level(if is_debug {
            LevelFilter::Debug
        } else {
            LevelFilter::Info
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_in_messages_of_libraries_are_not_logged() {
        let path = std::env::temp_dir().join(format!("gw2rpc-{}.log", std::process::id()));
        let logger = Logger(Mutex::new(File::create(&path).unwrap()));

        for target in ["ureq_proto::client", "gw2rpc_core::api"] {
            logger.log(
                &Record::builder()
                    .target(target)
                    .level(Level::Warn)
                    .args(format_args!("from {target}"))
                    .build(),
            );
        }

        let content = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(content.ends_with("Z Warning: from gw2rpc_core::api\n"));
        assert_eq!(content.lines().count(), 1);
    }
}
