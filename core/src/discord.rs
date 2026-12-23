//! Sends the presence to the local Discord app.
//!
//! Nothing here waits for Discord: a hanging Discord must never hang the game when the addon is
//! unloaded.

use crate::presence::{Button, Presence};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io, process,
    time::{Duration, Instant, SystemTime},
};

const APPLICATION_ID: &str = "385475290614464513";

const MAX_TEXT_BYTES: usize = 128;
const MAX_LABEL_BYTES: usize = 31;
const ELLIPSIS: &str = "...";

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

/// Larger than anything Discord sends. Protects against garbage.
const MAX_FRAME_BYTES: usize = 1024 * 1024;

/// A connection to Discord.
pub trait Connection {
    fn write(&mut self, data: &[u8]) -> io::Result<()>;
    /// Appends what has arrived to the buffer, without waiting for more.
    fn read_available(&mut self, buffer: &mut Vec<u8>) -> io::Result<()>;
}

type Connect = Box<dyn FnMut() -> Option<Box<dyn Connection>>>;

struct Session {
    connection: Box<dyn Connection>,
    received: Vec<u8>,
    is_ready: bool,
    /// Since when an answer has been missing.
    waiting_since: Option<Instant>,
}

/// Keeps Discord up to date. Discord may be started or restarted at any time.
pub struct DiscordClient {
    connect: Connect,
    session: Option<Session>,
    retry_at: Option<Instant>,
    last_sent: Option<Presence>,
    limiter: RateLimiter,
    message_count: u64,
}

impl DiscordClient {
    const RETRY_DELAY: Duration = Duration::from_secs(5);
    const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

    pub fn new(connect: Connect) -> Self {
        Self {
            connect,
            session: None,
            retry_at: None,
            last_sent: None,
            limiter: RateLimiter::new(5, Duration::from_secs(20)), // Discord's limit
            message_count: 0,
        }
    }

    pub fn is_connected(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| session.is_ready)
    }

    /// Shows the presence, connecting first if needed. Call this regularly: updates that cannot
    /// be sent yet are dropped in favour of the next, more recent one.
    pub fn show(&mut self, presence: &Presence, now: Instant) {
        if self.session.is_none() {
            self.open(now);
        }

        if let Err(e) = self.update(presence, now) {
            log::info!("Lost the connection to Discord: {e}");
            self.session = None;
            self.last_sent = None;
            self.retry_at = Some(now + Self::RETRY_DELAY);
        }
    }

    /// Removes the presence. Discord does so by itself once the connection is closed.
    pub fn hide(&mut self) {
        self.session = None;
        self.last_sent = None;
        self.retry_at = None;
    }

    fn open(&mut self, now: Instant) {
        if self.retry_at.is_some_and(|at| now < at) {
            return;
        }

        self.retry_at = Some(now + Self::RETRY_DELAY);

        let Some(mut connection) = (self.connect)() else {
            return;
        };

        let handshake = json!({ "v": 1, "client_id": APPLICATION_ID });

        if connection.write(&encode(HANDSHAKE, &handshake)).is_ok() {
            self.session = Some(Session {
                connection,
                received: Vec::new(),
                is_ready: false,
                waiting_since: Some(now),
            });
        }
    }

    fn update(&mut self, presence: &Presence, now: Instant) -> io::Result<()> {
        let Some(session) = &mut self.session else {
            return Ok(());
        };

        session.receive()?;

        // Writing could block once Discord stops reading, so give up long before that.
        if session
            .waiting_since
            .is_some_and(|since| now.duration_since(since) >= Self::ANSWER_TIMEOUT)
        {
            return Err(io::Error::other("Discord does not answer"));
        }

        if !session.is_ready
            || self.last_sent.as_ref() == Some(presence)
            || !self.limiter.try_acquire(now)
        {
            return Ok(());
        }

        self.message_count += 1;

        let message = json!({
            "cmd": "SET_ACTIVITY",
            "nonce": self.message_count.to_string(),
            "args": { "pid": process::id(), "activity": to_activity(presence) }
        });

        session.connection.write(&encode(FRAME, &message))?;
        session.waiting_since.get_or_insert(now);
        self.last_sent = Some(presence.clone());
        Ok(())
    }
}

impl Session {
    fn receive(&mut self) -> io::Result<()> {
        self.connection.read_available(&mut self.received)?;

        while let Some((kind, message)) = decode(&mut self.received)? {
            self.waiting_since = None;

            match kind {
                FRAME if message["evt"] == "READY" => {
                    log::info!("Connected to Discord");
                    self.is_ready = true;
                }
                FRAME if message["evt"] == "ERROR" => {
                    log::warn!("Discord reported an error: {}", message["data"]["message"]);
                }
                CLOSE => {
                    return Err(io::Error::other(format!("closed by Discord: {message}")));
                }
                PING => self.connection.write(&encode(PONG, &message))?,
                _ => {}
            }
        }

        Ok(())
    }
}

fn encode(kind: u32, message: &Value) -> Vec<u8> {
    let body = message.to_string().into_bytes();
    let mut data = Vec::with_capacity(8 + body.len());

    data.extend(kind.to_le_bytes());
    data.extend((body.len() as u32).to_le_bytes());
    data.extend(body);
    data
}

/// Takes the first complete message out of the buffer.
fn decode(buffer: &mut Vec<u8>) -> io::Result<Option<(u32, Value)>> {
    let Some((header, rest)) = buffer.split_first_chunk::<8>() else {
        return Ok(None);
    };

    let [k0, k1, k2, k3, l0, l1, l2, l3] = *header;
    let kind = u32::from_le_bytes([k0, k1, k2, k3]);
    let length = u32::from_le_bytes([l0, l1, l2, l3]) as usize;

    if length > MAX_FRAME_BYTES {
        return Err(io::Error::other("received an oversized message"));
    }

    let Some(body) = rest.get(..length) else {
        return Ok(None);
    };

    let message = serde_json::from_slice(body)?;
    buffer.drain(..8 + length);
    Ok(Some((kind, message)))
}

/// Converts the presence to Discord's format, within Discord's length limits.
fn to_activity(presence: &Presence) -> Value {
    let website = Button {
        label: "GW2RPC.info ↗️".into(),
        url: "https://gw2rpc.info".into(),
    };

    // A shortened label would cut off the chat code, so such a button is left out.
    let buttons: Vec<_> = presence
        .button
        .iter()
        .filter(|button| button.label.len() <= MAX_LABEL_BYTES)
        .chain([&website])
        .map(|button| json!({ "label": button.label, "url": button.url }))
        .collect();

    let mut activity = json!({
        "assets": {
            "large_image": presence.large_image,
            "small_image": presence.small_image
        },
        "buttons": buttons
    });

    // Discord rejects some fields if they are null, so unused ones are left out.
    for (key, text) in [("details", &presence.details), ("state", &presence.state)] {
        if let Some(text) = fit(text) {
            activity[key] = text.into();
        }
    }

    for (key, text) in [
        ("large_text", &presence.large_text),
        ("small_text", &presence.small_text),
    ] {
        if let Some(text) = fit(text) {
            activity["assets"][key] = text.into();
        }
    }

    if let Some(start) = presence.started_at {
        let since_epoch = start
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        activity["timestamps"] = json!({ "start": since_epoch.as_millis() as u64 });
    }

    // Discord adds this to the state, such as "in Queensdale (3 of 5)".
    if let Some(group) = presence.group {
        activity["party"] = json!({ "size": [group.size, group.capacity()] });
    }

    activity
}

/// Shortens a text to Discord's limit without splitting a character.
fn fit(text: &str) -> Option<String> {
    if text.encode_utf16().count() < 2 {
        return None; // Discord rejects texts this short.
    }

    if text.len() <= MAX_TEXT_BYTES {
        return Some(text.into());
    }

    let end = text.floor_char_boundary(MAX_TEXT_BYTES - ELLIPSIS.len());
    Some(format!("{}{ELLIPSIS}", &text[..end]))
}

/// Allows a number of actions within any window of time.
struct RateLimiter {
    limit: usize,
    window: Duration,
    recent: VecDeque<Instant>,
}

impl RateLimiter {
    fn new(limit: usize, window: Duration) -> Self {
        Self {
            limit,
            window,
            recent: VecDeque::new(),
        }
    }

    fn try_acquire(&mut self, now: Instant) -> bool {
        while let Some(oldest) = self.recent.front()
            && now.duration_since(*oldest) >= self.window
        {
            self.recent.pop_front();
        }

        if self.recent.len() >= self.limit {
            return false;
        }

        self.recent.push_back(now);
        true
    }
}

/// Discord's named pipe.
#[cfg(windows)]
pub mod pipe {
    use super::Connection;
    use std::{
        fs::{File, OpenOptions},
        io::{self, Read, Write},
        os::windows::io::AsRawHandle,
    };
    use windows::Win32::{Foundation::HANDLE, System::Pipes::PeekNamedPipe};

    /// Several Discord apps can run at once. The first one found is used.
    pub fn connect() -> Option<Box<dyn Connection>> {
        (0..10).find_map(|number| {
            let path = format!(r"\\.\pipe\discord-ipc-{number}");
            let pipe = OpenOptions::new().read(true).write(true).open(path).ok()?;
            Some(Box::new(Pipe(pipe)) as _)
        })
    }

    struct Pipe(File);

    impl Connection for Pipe {
        fn write(&mut self, data: &[u8]) -> io::Result<()> {
            self.0.write_all(data)
        }

        fn read_available(&mut self, buffer: &mut Vec<u8>) -> io::Result<()> {
            loop {
                let mut available = 0;
                let handle = HANDLE(self.0.as_raw_handle());

                // SAFETY: the handle is open, and the pointer is valid during the call.
                unsafe { PeekNamedPipe(handle, None, 0, None, Some(&mut available), None) }?;

                if available == 0 {
                    return Ok(());
                }

                let start = buffer.len();
                buffer.resize(start + available as usize, 0);
                let result = self.0.read(&mut buffer[start..]);
                buffer.truncate(start + result.as_ref().copied().unwrap_or_default());
                result?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::{Group, GroupKind},
        localization::{Language, Localizer},
        presence::copy_paste_link,
        test_data::queensdale,
    };
    use std::{cell::RefCell, rc::Rc};

    /// Discord's side of the connection.
    #[derive(Default)]
    struct FakeDiscord {
        is_running: bool,
        connections: usize,
        written: Vec<u8>,
        answers: Vec<u8>,
    }

    impl FakeDiscord {
        fn answer(&mut self, kind: u32, message: Value) {
            self.answers.extend(encode(kind, &message));
        }

        fn take_messages(&mut self) -> Vec<(u32, Value)> {
            std::iter::from_fn(|| decode(&mut self.written).unwrap()).collect()
        }
    }

    type Shared = Rc<RefCell<FakeDiscord>>;

    impl Connection for Shared {
        fn write(&mut self, data: &[u8]) -> io::Result<()> {
            let mut discord = self.borrow_mut();
            if !discord.is_running {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            discord.written.extend(data);
            Ok(())
        }

        fn read_available(&mut self, buffer: &mut Vec<u8>) -> io::Result<()> {
            let mut discord = self.borrow_mut();
            if !discord.is_running {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            buffer.append(&mut discord.answers);
            Ok(())
        }
    }

    fn setup() -> (Shared, DiscordClient) {
        let discord = Shared::default();
        discord.borrow_mut().is_running = true;

        let remote = discord.clone();
        let client = DiscordClient::new(Box::new(move || {
            let mut state = remote.borrow_mut();
            state.is_running.then(|| {
                state.connections += 1;
                Box::new(remote.clone()) as _
            })
        }));

        (discord, client)
    }

    fn state(text: &str) -> Presence {
        Presence {
            state: text.into(),
            ..Presence::default()
        }
    }

    fn ready() -> Value {
        json!({ "cmd": "DISPATCH", "evt": "READY" })
    }

    #[test]
    fn waits_for_discord_to_be_ready() {
        let (discord, mut client) = setup();
        let now = Instant::now();

        client.show(&state("one"), now);
        assert!(!client.is_connected());
        let messages = discord.borrow_mut().take_messages();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].0, HANDSHAKE);
        assert_eq!(messages[0].1["client_id"], APPLICATION_ID);

        discord.borrow_mut().answer(FRAME, ready());
        client.show(&state("two"), now);
        assert!(client.is_connected());
        let messages = discord.borrow_mut().take_messages();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].1["cmd"], "SET_ACTIVITY");
        assert_eq!(messages[0].1["args"]["activity"]["state"], "two");

        client.show(&state("two"), now); // unchanged
        assert!(discord.borrow_mut().take_messages().is_empty());
    }

    #[test]
    fn sends_again_after_discord_restarted() {
        let (discord, mut client) = setup();
        let now = Instant::now();

        discord.borrow_mut().answer(FRAME, ready());
        client.show(&state("one"), now);

        discord.borrow_mut().is_running = false;
        client.show(&state("one"), now);
        assert!(!client.is_connected());

        discord.borrow_mut().is_running = true;
        discord.borrow_mut().written.clear();
        client.show(&state("one"), now + Duration::from_secs(4));
        assert_eq!(discord.borrow().connections, 1); // too early

        discord.borrow_mut().answer(FRAME, ready());
        client.show(&state("one"), now + Duration::from_secs(5));
        assert!(client.is_connected());
        assert_eq!(discord.borrow_mut().take_messages().len(), 2);
    }

    #[test]
    fn can_be_hidden_and_shown_again() {
        let (discord, mut client) = setup();
        let now = Instant::now();

        discord.borrow_mut().answer(FRAME, ready());
        client.show(&state("one"), now);
        assert!(client.is_connected());
        assert_eq!(Rc::strong_count(&discord), 3);

        client.hide();
        assert!(!client.is_connected());
        assert_eq!(Rc::strong_count(&discord), 2); // the connection was closed

        discord.borrow_mut().take_messages();
        discord.borrow_mut().answer(FRAME, ready());
        client.show(&state("one"), now);
        assert!(client.is_connected());
        assert_eq!(discord.borrow_mut().take_messages().len(), 2);
    }

    #[test]
    fn gives_up_on_a_silent_discord() {
        let (discord, mut client) = setup();
        let now = Instant::now();

        client.show(&state("one"), now);
        client.show(&state("one"), now + Duration::from_secs(29));
        assert!(client.session.is_some());
        client.show(&state("one"), now + Duration::from_secs(30));
        assert!(client.session.is_none());

        // Also after the connection was established.
        discord.borrow_mut().answer(FRAME, ready());
        client.show(&state("one"), now + Duration::from_secs(40));
        assert!(client.is_connected());
        client.show(&state("two"), now + Duration::from_secs(60));
        client.show(&state("two"), now + Duration::from_secs(70));
        assert!(!client.is_connected());
    }

    #[test]
    fn answers_pings_and_handles_closing() {
        let (discord, mut client) = setup();
        let now = Instant::now();

        discord.borrow_mut().answer(FRAME, ready());
        discord.borrow_mut().answer(PING, json!({ "a": 1 }));
        client.show(&state("one"), now);
        let messages = discord.borrow_mut().take_messages();
        assert!(messages.contains(&(PONG, json!({ "a": 1 }))));

        discord.borrow_mut().answer(CLOSE, json!({ "code": 4000 }));
        client.show(&state("one"), now);
        assert!(!client.is_connected());
    }

    #[test]
    fn messages_can_arrive_in_pieces() {
        let data = encode(FRAME, &ready());
        let mut buffer = Vec::new();

        for byte in &data[..data.len() - 1] {
            buffer.push(*byte);
            assert_eq!(decode(&mut buffer).unwrap(), None);
        }

        buffer.push(data[data.len() - 1]);
        assert_eq!(decode(&mut buffer).unwrap(), Some((FRAME, ready())));
        assert!(buffer.is_empty());

        assert!(decode(&mut vec![0xFF; 8]).is_err());
    }

    #[test]
    fn unused_fields_are_left_out() {
        let activity = to_activity(&Presence::not_in_game(
            "GW2RPC",
            &Localizer::new(Language::English),
        ));

        assert_eq!(activity["state"], "in character selection / loading screen");
        assert_eq!(activity.get("details"), None);
        assert_eq!(activity.get("timestamps"), None);
        assert_eq!(activity.get("party"), None);
        assert_eq!(activity["buttons"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn timer_starts_in_milliseconds() {
        let presence = Presence {
            started_at: Some(SystemTime::UNIX_EPOCH + Duration::from_millis(1500)),
            ..Presence::default()
        };
        assert_eq!(to_activity(&presence)["timestamps"]["start"], 1500);
    }

    #[test]
    fn group_size_comes_with_its_limit() {
        for (kind, capacity) in [
            (GroupKind::Party, 5),
            (GroupKind::RaidSquad, 10),
            (GroupKind::Squad, 50),
        ] {
            let presence = Presence {
                group: Some(Group { kind, size: 3 }),
                ..Presence::default()
            };
            assert_eq!(
                to_activity(&presence)["party"]["size"],
                json!([3, capacity])
            );
        }
    }

    #[test]
    fn chat_code_button_fits_in_every_language() {
        let poi = &queensdale().points_of_interest[0];

        for language in Language::ALL {
            let text = Localizer::new(language);
            let presence = Presence {
                button: Some(Button {
                    label: format!("{} PoI: {}", text.get("Closest"), poi.chat_link),
                    url: copy_paste_link(poi, "Logan Thackeray"),
                }),
                ..Presence::default()
            };

            let activity = to_activity(&presence);
            let buttons = activity["buttons"].as_array().unwrap();
            assert_eq!(buttons.len(), 2, "{language:?}");
        }
    }

    #[test]
    fn long_texts_are_shortened_by_bytes() {
        for character in ["ä", "⚔️", "😀", "x"] {
            let fitted = fit(&character.repeat(200)).unwrap();
            assert!((120..=128).contains(&fitted.len()));
            assert!(fitted.ends_with(ELLIPSIS));
        }

        assert_eq!(fit("x"), None);
        assert_eq!(fit("xy"), Some("xy".into()));
    }

    #[test]
    fn rate_limiter_allows_five_per_window() {
        let mut limiter = RateLimiter::new(5, Duration::from_secs(20));
        let now = Instant::now();
        let at = |second| now + Duration::from_secs(second);

        assert!((0..5).all(|second| limiter.try_acquire(at(second))));
        assert!(!limiter.try_acquire(at(19)));
        assert!(limiter.try_acquire(at(20)));
        assert!(!limiter.try_acquire(at(20)));
    }
}
