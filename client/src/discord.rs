//! Talks to the Discord client on this computer through its named pipe.

use crate::presence::Presence;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

const APPLICATION_ID: &str = "385475290614464513";
const MAX_TEXT_BYTES: usize = 128;
const MAX_LABEL_CHARS: usize = 32;
const MAX_FRAME: usize = 1024 * 1024;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

pub trait Pipe: Read + Write {}
impl<T: Read + Write> Pipe for T {}

pub struct Connection<P> {
    pipe: P,
    nonce: u64,
}

impl<P: Pipe> Connection<P> {
    pub fn open(pipe: P) -> io::Result<Self> {
        let mut connection = Self { pipe, nonce: 0 };
        connection.send(HANDSHAKE, &json!({ "v": 1, "client_id": APPLICATION_ID }))?;
        connection.receive()?;
        Ok(connection)
    }

    pub fn show(&mut self, presence: &Presence) -> io::Result<()> {
        self.nonce += 1;
        let nonce = self.nonce.to_string();
        let arguments = json!({ "pid": std::process::id(), "activity": to_activity(presence) });
        self.send(FRAME, &json!({ "cmd": "SET_ACTIVITY", "args": arguments, "nonce": nonce }))?;

        // Other messages may arrive before the answer.
        for _ in 0..10 {
            let answer = self.receive()?;
            if answer["nonce"] == nonce.as_str() {
                if answer["evt"] == "ERROR" {
                    crate::log!("Discord rejected the status: {}", answer["data"]["message"]);
                }
                return Ok(());
            }
        }
        Err(io::Error::other("Discord did not confirm the status"))
    }

    fn send(&mut self, kind: u32, content: &Value) -> io::Result<()> {
        let content = content.to_string();
        let mut frame = Vec::with_capacity(8 + content.len());
        frame.extend(kind.to_le_bytes());
        frame.extend((content.len() as u32).to_le_bytes());
        frame.extend(content.as_bytes());
        // At once, because Discord does not expect a frame in several parts.
        self.pipe.write_all(&frame)
    }

    fn receive(&mut self) -> io::Result<Value> {
        loop {
            let mut header = [0; 8];
            self.pipe.read_exact(&mut header)?;
            let [kind, length] = [0, 4].map(|start| u32::from_le_bytes(header[start..start + 4].try_into().unwrap()));
            if length as usize > MAX_FRAME {
                return Err(io::Error::other("Discord sent a frame that is too long"));
            }
            let mut content = vec![0; length as usize];
            self.pipe.read_exact(&mut content)?;
            let content = serde_json::from_slice(&content).unwrap_or_default();
            match kind {
                PING => self.send(PONG, &content)?,
                CLOSE => return Err(io::Error::other(format!("Discord closed the connection: {content}"))),
                _ => return Ok(content),
            }
        }
    }
}

fn to_activity(presence: &Presence) -> Value {
    let mut buttons = Vec::new();
    // A shortened label would cut off the chat code, so such a button is left out.
    if let Some(button) = presence.button.as_ref().filter(|button| button.label.chars().count() <= MAX_LABEL_CHARS) {
        buttons.push(json!({ "label": button.label, "url": button.url }));
    }
    buttons.push(json!({ "label": "GW2RPC.info ↗️", "url": "https://gw2rpc.info" }));

    let mut activity = json!({
        "assets": {
            "large_image": presence.large_image,
            "large_text": fit(&presence.large_text),
            "small_image": presence.small_image,
            "small_text": fit(&presence.small_text),
        },
        "buttons": buttons,
    });
    // Discord rejects texts that are shorter than this.
    for (key, text) in [("details", &presence.details), ("state", &presence.state)] {
        if text.chars().count() >= 2 {
            activity[key] = json!(fit(text));
        }
    }
    if let Some(start) = presence.started_at {
        activity["timestamps"] = json!({ "start": start });
    }
    activity
}

/// Shortens a text to the limit of Discord without splitting a character.
fn fit(text: &str) -> String {
    if text.len() <= MAX_TEXT_BYTES {
        return text.to_owned();
    }
    let end = (0..=MAX_TEXT_BYTES - 3).rev().find(|&end| text.is_char_boundary(end)).unwrap_or(0);
    format!("{}...", &text[..end])
}

/// Discord accepts five updates in 20 seconds.
#[derive(Default)]
pub struct RateLimiter(VecDeque<Instant>);

impl RateLimiter {
    pub fn allows(&mut self, now: Instant) -> bool {
        while self.0.front().is_some_and(|time| now.duration_since(*time) >= Duration::from_secs(20)) {
            self.0.pop_front();
        }
        let is_allowed = self.0.len() < 5;
        if is_allowed {
            self.0.push_back(now);
        }
        is_allowed
    }
}

#[cfg(windows)]
pub use client::Discord;

#[cfg(windows)]
mod client {
    use super::*;
    use std::fs::{File, OpenOptions};
    use std::sync::{Arc, Mutex};

    const RECONNECT_DELAY: Duration = Duration::from_secs(5);

    /// Shows the presence in the background, so that a slow Discord does not hold up anything.
    /// Discord may be started or restarted at any time.
    pub struct Discord(Arc<Mutex<Option<Presence>>>);

    impl Discord {
        pub fn start() -> Self {
            let wanted = Arc::new(Mutex::new(None));
            std::thread::spawn({
                let wanted = wanted.clone();
                move || run(&wanted)
            });
            Self(wanted)
        }

        /// `None` removes the presence.
        pub fn show(&self, presence: Option<Presence>) {
            *self.0.lock().unwrap() = presence;
        }
    }

    fn run(wanted: &Mutex<Option<Presence>>) {
        let mut connection: Option<Connection<File>> = None;
        let mut shown: Option<Presence> = None;
        let mut limiter = RateLimiter::default();
        let mut next_attempt = Instant::now();

        loop {
            std::thread::sleep(Duration::from_millis(250));
            let wanted = wanted.lock().unwrap().clone();

            let Some(presence) = wanted else {
                // Discord removes the presence when the connection is closed.
                (connection, shown) = (None, None);
                continue;
            };
            if connection.is_none() {
                if Instant::now() < next_attempt {
                    continue;
                }
                next_attempt = Instant::now() + RECONNECT_DELAY;
                shown = None;
                connection = connect();
            }
            let Some(open) = &mut connection else { continue };
            // Repeated from time to time, because this is how a closed Discord is noticed.
            if shown.as_ref() == Some(&presence) && Instant::now() < next_attempt {
                continue;
            }
            if !limiter.allows(Instant::now()) {
                continue;
            }
            next_attempt = Instant::now() + Duration::from_secs(15);
            match open.show(&presence) {
                Ok(()) => {
                    crate::debug!("Shown on Discord: {} / {}", presence.details, presence.state);
                    shown = Some(presence);
                }
                Err(error) => {
                    crate::log!("Lost the connection to Discord: {error}");
                    connection = None;
                    next_attempt = Instant::now() + RECONNECT_DELAY;
                }
            }
        }
    }

    fn connect() -> Option<Connection<File>> {
        (0..10).find_map(|number| {
            let pipe =
                OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{number}")).ok()?;
            match Connection::open(pipe) {
                Ok(connection) => {
                    crate::log!("Connected to Discord");
                    Some(connection)
                }
                Err(error) => {
                    crate::log!("Discord did not accept the connection: {error}");
                    None
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locale::Translator;
    use crate::presence::Button;

    /// Answers with prepared frames and remembers what was written.
    #[derive(Default)]
    struct FakePipe {
        incoming: VecDeque<u8>,
        written: Vec<u8>,
    }

    impl FakePipe {
        fn answer(mut self, kind: u32, content: &str) -> Self {
            self.incoming.extend(kind.to_le_bytes());
            self.incoming.extend((content.len() as u32).to_le_bytes());
            self.incoming.extend(content.as_bytes());
            self
        }

        fn frames(&self) -> Vec<(u32, Value)> {
            let (mut rest, mut frames) = (self.written.as_slice(), vec![]);
            while let [a, b, c, d, e, f, g, h, tail @ ..] = rest {
                let length = u32::from_le_bytes([*e, *f, *g, *h]) as usize;
                frames.push((u32::from_le_bytes([*a, *b, *c, *d]), serde_json::from_slice(&tail[..length]).unwrap()));
                rest = &tail[length..];
            }
            frames
        }
    }

    impl Read for FakePipe {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.incoming.read(buffer)
        }
    }
    impl Write for FakePipe {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.written.write(buffer)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn presence() -> Presence {
        Presence {
            button: Some(Button { label: "Closest PoI: [&BPgAAAA=]".into(), url: "https://x".into() }),
            ..Presence::not_in_game(&Translator::new("en"))
        }
    }

    #[test]
    fn follows_the_protocol() {
        let pipe = FakePipe::default()
            .answer(FRAME, r#"{"cmd":"DISPATCH","evt":"READY"}"#)
            .answer(PING, r#"{"n":1}"#)
            .answer(FRAME, r#"{"cmd":"DISPATCH","evt":"OTHER"}"#)
            .answer(FRAME, r#"{"cmd":"SET_ACTIVITY","nonce":"1"}"#);
        let mut connection = Connection::open(pipe).unwrap();
        connection.show(&presence()).unwrap();

        let frames = connection.pipe.frames();
        assert_eq!(frames.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(), [HANDSHAKE, FRAME, PONG]);
        assert_eq!(frames[0].1["client_id"], APPLICATION_ID);
        let activity = &frames[1].1["args"]["activity"];
        assert_eq!(activity["state"], "in character selection / loading screen");
        assert_eq!(activity["buttons"].as_array().unwrap().len(), 2);
        assert!(activity.get("details").is_none() && activity.get("timestamps").is_none());

        assert!(connection.show(&presence()).is_err(), "the pipe is closed now");
    }

    #[test]
    fn notices_that_discord_closes() {
        let pipe = FakePipe::default().answer(CLOSE, r#"{"code":4000}"#);
        assert!(Connection::open(pipe).is_err());
    }

    #[test]
    fn respects_the_limits() {
        for character in ["ä", "⚔️", "😀", "x"] {
            let fitted = fit(&character.repeat(200));
            assert!((120..=128).contains(&fitted.len()) && fitted.ends_with("..."));
        }
        let mut long = presence();
        long.button.as_mut().unwrap().label = "x".repeat(33);
        assert_eq!(to_activity(&long)["buttons"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn button_fits_in_every_language() {
        for language in ["en", "de", "es", "fr", "pt-br"] {
            let label = format!("{} PoI: [&BPgAAAA=]", Translator::new(language).get("Closest"));
            assert!(label.chars().count() <= MAX_LABEL_CHARS, "{label}");
        }
    }

    #[test]
    fn limits_updates() {
        let (mut limiter, start) = (RateLimiter::default(), Instant::now());
        let allowed = |limiter: &mut RateLimiter, second| limiter.allows(start + Duration::from_secs(second));
        assert!((0..5).all(|second| allowed(&mut limiter, second)));
        assert!(!allowed(&mut limiter, 19));
        assert!(allowed(&mut limiter, 20) && !allowed(&mut limiter, 20));
    }
}
