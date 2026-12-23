//! Shares the position of the player's character on the live map of gw2rpc.info, if they turned
//! that on.
//!
//! - Without that, this module makes no request at all.
//! - Positions are only sent from open world maps and cities. If the list of these maps is not
//!   available, nothing is sent.
//! - The name of the character is only sent if the player turned that on as well.
//! - Each call makes at most one request. So the settings are never outdated when a position is
//!   sent, even if the request before it took long.
//! - The position is rounded to about 30 metres. The id is random and new each time.

use crate::{
    game::{GameSnapshot, MapDetails},
    http::Http,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

const POSITION_URL: &str = "https://gw2rpc.info/api/live/position";
const LEAVE_URL: &str = "https://gw2rpc.info/api/live/leave";
const MAPS_URL: &str = "https://gw2rpc.info/data/live-maps.json";

/// In continent coordinates. The same as on the server, which never gets to know more.
const GRID: f64 = 48.0;

/// How the server knows the player at the moment.
#[derive(Debug)]
struct Session {
    id: String,
    name: Option<String>,
    last_shared: Instant,
}

#[derive(Debug, Default)]
pub struct LiveMap {
    allowed_maps: Option<HashSet<i32>>,
    session: Option<Session>,
    next_share: Option<Instant>,
    next_leave: Option<Instant>,
    next_maps_request: Option<Instant>,
    has_failed: bool,
}

impl LiveMap {
    const INTERVAL: Duration = Duration::from_secs(10);
    const LEAVE_RETRY_DELAY: Duration = Duration::from_secs(3);
    /// After this time, the server has forgotten the player by itself.
    const SERVER_TIMEOUT: Duration = Duration::from_secs(90);

    /// Whether the server may currently know a position.
    pub fn is_sharing(&self) -> bool {
        self.session.is_some()
    }

    /// Shares the position if it is time to. Only call this if the player opted in.
    /// `map` is empty until its details are known. `shows_name` says whether the player also chose
    /// to show the name of their character.
    pub fn share(
        &mut self,
        http: &dyn Http,
        game: &GameSnapshot,
        map: Option<&MapDetails>,
        shows_name: bool,
        now: Instant,
    ) {
        if self.allowed_maps.is_none() && is_due(self.next_maps_request, now) {
            self.next_maps_request = Some(now + Self::INTERVAL);
            self.allowed_maps = self.load_allowed_maps(http);
            return;
        }

        let is_allowed = !map.is_some_and(MapDetails::is_wvw)
            && self
                .allowed_maps
                .as_ref()
                .is_some_and(|maps| maps.contains(&game.map_id));

        if !is_allowed {
            // Checked every time and not only when it is time to share, so that nobody stays
            // visible after entering WvW, for example.
            self.leave(http, now);
            return;
        }

        let Some(position) = map.and_then(|map| map.to_continent(game.position)) else {
            return;
        };

        let name = shows_name.then(|| game.character_name.clone());

        if self
            .session
            .as_ref()
            .is_some_and(|session| session.name != name)
        {
            // Start over with a new id. Otherwise a name would also reveal who the anonymous
            // player was before, or stay visible for a while after it was turned off.
            self.leave(http, now);
            self.next_share = None;
            return;
        }

        if !is_due(self.next_share, now) {
            return;
        }

        let id = match &self.session {
            Some(session) => session.id.clone(),
            None => match random_id() {
                Some(id) => id,
                None => return,
            },
        };

        let round = |value: f64| (value / GRID).round() * GRID;
        let mut content = json!({
            "id": id,
            "map": game.map_id,
            "x": round(position.x),
            "y": round(position.y),
            "profession": game.profession_id,
            "specialization": game.specialization_id,
            "mount": game.mount_id,
            "commander": game.is_commander
        });
        if let Some(name) = &name {
            content["name"] = name.as_str().into();
        }

        self.next_share = Some(now + Self::INTERVAL);
        self.session = Some(Session {
            id,
            name,
            last_shared: now,
        });
        self.send(http, POSITION_URL, &content);
    }

    /// Removes the player from the map. Does nothing if they are not on it.
    pub fn leave(&mut self, http: &dyn Http, now: Instant) {
        let Some(session) = &self.session else {
            return;
        };

        if !is_due(self.next_leave, now) {
            return;
        }

        let is_forgotten = now.duration_since(session.last_shared) >= Self::SERVER_TIMEOUT;
        let content = json!({ "id": session.id });

        // If the server cannot be reached, try again until it has forgotten the player anyway.
        if self.send(http, LEAVE_URL, &content) || is_forgotten {
            self.session = None;
            self.next_leave = None;
        } else {
            self.next_leave = Some(now + Self::LEAVE_RETRY_DELAY);
        }
    }

    fn send(&mut self, http: &dyn Http, url: &str, content: &Value) -> bool {
        match http.post_json(url, &content.to_string()) {
            Ok(()) => self.has_failed = false,
            Err(e) => self.report(&format!("Could not reach the live map: {e}")),
        }
        !self.has_failed
    }

    fn load_allowed_maps(&mut self, http: &dyn Http) -> Option<HashSet<i32>> {
        let maps = http
            .get(MAPS_URL, None)
            .map_err(|e| e.to_string())
            .and_then(|json| {
                serde_json::from_str::<HashMap<i32, Value>>(&json).map_err(|e| e.to_string())
            });

        match maps {
            Ok(maps) => Some(maps.into_keys().collect()),
            Err(e) => {
                self.report(&format!("Could not load the maps of the live map: {e}"));
                None
            }
        }
    }

    /// Logs a problem only once until something works again.
    fn report(&mut self, problem: &str) {
        if !self.has_failed {
            log::warn!("{problem}");
        }
        self.has_failed = true;
    }
}

fn is_due(time: Option<Instant>, now: Instant) -> bool {
    time.is_none_or(|time| now >= time)
}

fn random_id() -> Option<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        http::HttpError,
        test_data::{FakeHttp, at_continent, player, queensdale},
    };

    struct Setup {
        http: FakeHttp,
        live_map: LiveMap,
        start: Instant,
    }

    impl Setup {
        fn new() -> Self {
            let http = FakeHttp::default();
            http.respond(
                MAPS_URL,
                Ok(r#"{"15":{"name":"Queensdale","rect":[0,0,1,1]}}"#),
            );
            Self {
                http,
                live_map: LiveMap::default(),
                start: Instant::now(),
            }
        }

        fn share(&mut self, second: u64) {
            self.share_as(second, false);
        }

        fn share_as(&mut self, second: u64, shows_name: bool) {
            self.share_from(second, &queensdale(), shows_name);
        }

        fn share_from(&mut self, second: u64, map: &MapDetails, shows_name: bool) {
            self.share_with_details(second, map.id, Some(map), shows_name);
        }

        fn share_with_details(
            &mut self,
            second: u64,
            map_id: i32,
            map: Option<&MapDetails>,
            shows_name: bool,
        ) {
            let mut game = player();
            game.map_id = map_id;
            game.position = at_continent(&queensdale(), 44010.0, 29003.0, 12.0);
            let now = self.start + Duration::from_secs(second);
            self.live_map.share(&self.http, &game, map, shows_name, now);
        }

        fn leave(&mut self, second: u64) {
            let now = self.start + Duration::from_secs(second);
            self.live_map.leave(&self.http, now);
        }

        /// The contents that were sent to this address.
        fn sent_to(&self, url: &str) -> Vec<Value> {
            let posts = self.http.posts.borrow();
            let contents = posts.iter().filter(|(to, _)| to == url);
            contents
                .map(|(_, body)| serde_json::from_str(body).unwrap())
                .collect()
        }

        fn post_urls(&self) -> Vec<String> {
            self.http
                .posts
                .borrow()
                .iter()
                .map(|(url, _)| url.clone())
                .collect()
        }
    }

    fn elsewhere(id: i32, region: i32) -> MapDetails {
        MapDetails {
            id,
            region_id: Some(region),
            ..queensdale()
        }
    }

    #[test]
    fn sends_nothing_without_opt_in() {
        let mut setup = Setup::new();
        (0..300).for_each(|second| setup.leave(second));

        assert_eq!(setup.http.request_count(), 0);
        assert!(setup.post_urls().is_empty());
    }

    #[test]
    fn sends_only_what_the_player_was_told() {
        let mut setup = Setup::new();
        (0..2).for_each(|second| setup.share(second));

        let sent = &setup.sent_to(POSITION_URL)[0];
        let mut keys: Vec<_> = sent
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();

        assert_eq!(
            keys,
            [
                "commander",
                "id",
                "map",
                "mount",
                "profession",
                "specialization",
                "x",
                "y"
            ]
        );
        assert_eq!((&sent["x"], &sent["y"]), (&json!(44016.0), &json!(28992.0)));
        assert_eq!(sent["id"].as_str().unwrap().len(), 32);
    }

    #[test]
    fn sends_every_ten_seconds() {
        let mut setup = Setup::new();
        (0..60).for_each(|second| setup.share(second));
        assert_eq!(setup.sent_to(POSITION_URL).len(), 6);
    }

    #[test]
    fn opting_out_removes_the_player_at_once_and_for_good() {
        let mut setup = Setup::new();
        (0..2).for_each(|second| setup.share(second));
        (2..200).for_each(|second| setup.leave(second));

        assert_eq!(setup.post_urls(), [POSITION_URL, LEAVE_URL]);
        assert!(!setup.live_map.is_sharing());
    }

    #[test]
    fn entering_wvw_removes_the_player_at_once() {
        // Also while the details of the new map are still missing
        for map in [Some(&elsewhere(38, 7)), None] {
            let mut setup = Setup::new();
            (0..2).for_each(|second| setup.share(second));
            setup.share_with_details(2, 38, map, false);
            assert_eq!(setup.post_urls(), [POSITION_URL, LEAVE_URL]);

            (3..60).for_each(|second| setup.share_with_details(second, 38, map, false));
            assert_eq!(setup.post_urls().len(), 2);
        }
    }

    #[test]
    fn makes_one_request_at_a_time() {
        let mut setup = Setup::new();
        let mut before = 0;

        for second in 0..60 {
            setup.share_as(second, second % 7 < 3);
            let count = setup.http.request_count() + setup.post_urls().len();
            assert!(count <= before + 1);
            before = count;
        }
    }

    #[test]
    fn never_shares_from_other_maps() {
        // WvW, WvW with a wrong list, a raid, the PvP lobby and a guild hall
        for (id, region) in [(38, 7), (15, 7), (1062, 10), (350, 2), (1215, 12)] {
            let mut setup = Setup::new();
            (0..60).for_each(|second| setup.share_from(second, &elsewhere(id, region), true));
            assert!(setup.post_urls().is_empty());
        }

        let mut setup = Setup::new();
        (0..60).for_each(|second| setup.share_from(second, &MapDetails::unknown(15), true));
        assert!(setup.post_urls().is_empty());
    }

    #[test]
    fn shares_nothing_if_the_list_of_maps_is_missing() {
        let mut setup = Setup::new();
        setup.http.respond(MAPS_URL, Err(HttpError::Status(502)));
        (0..60).for_each(|second| setup.share(second));

        assert!(setup.post_urls().is_empty());
        assert_eq!(setup.http.request_count(), 6);
    }

    #[test]
    fn turning_the_name_on_or_off_starts_over_at_once() {
        let mut setup = Setup::new();
        (0..2).for_each(|second| setup.share_as(second, false));
        (2..4).for_each(|second| setup.share_as(second, true));
        (4..6).for_each(|second| setup.share_as(second, false));

        let sent = setup.sent_to(POSITION_URL);
        let names: Vec<_> = sent
            .iter()
            .map(|content| content["name"].as_str())
            .collect();
        let ids: HashSet<_> = sent.iter().map(|content| content["id"].as_str()).collect();

        assert_eq!(names, [None, Some("Logan Thackeray"), None]);
        assert_eq!(ids.len(), 3);
        assert_eq!(setup.sent_to(LEAVE_URL).len(), 2);
    }

    #[test]
    fn keeps_trying_to_leave() {
        let mut setup = Setup::new();
        (0..2).for_each(|second| setup.share(second));

        setup.http.post_error = Some(HttpError::Status(502));
        (2..11).for_each(|second| setup.leave(second));
        assert!(setup.live_map.is_sharing());
        assert_eq!(setup.sent_to(LEAVE_URL).len(), 3);

        setup.http.post_error = None;
        setup.leave(11);
        assert!(!setup.live_map.is_sharing());
    }
}
