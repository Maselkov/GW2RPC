//! Shares the player's position on the live map of gw2rpc.info, if they turned that on.
//!
//! - Without that, this module makes no request at all.
//! - Positions are only sent from open world maps and cities. If the list of these maps is not
//!   available, nothing is sent.
//! - The name of the character is only sent if the player turned that on as well.
//! - The position is rounded to about 30 metres. The id is random and new each time.

use crate::game::{Map, Snapshot};
use crate::http::Http;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const POSITION_URL: &str = "https://gw2rpc.info/api/live/position";
const LEAVE_URL: &str = "https://gw2rpc.info/api/live/leave";
const MAPS_URL: &str = "https://gw2rpc.info/data/live-maps.json";

const INTERVAL: u64 = 10;
/// After this time, the server has forgotten the player by itself.
const SERVER_TIMEOUT: u64 = 90;
const LEAVE_RETRY_DELAY: u64 = 3;
/// In continent coordinates. The same as on the server, which never gets to know more.
const GRID: f64 = 48.0;

/// Only exists for a player who opted in. All times are in seconds.
pub struct Sharing {
    pub game: Snapshot,
    pub map: Arc<Map>,
    pub shows_name: bool,
}

pub struct LiveMap {
    http: Arc<dyn Http>,
    allowed_maps: Option<HashSet<u32>>,
    id: Option<String>,
    name: Option<String>,
    last_shared: u64,
    next_share: u64,
    next_leave: u64,
    next_maps_request: u64,
    has_failed: bool,
}

impl LiveMap {
    pub fn new(http: Arc<dyn Http>) -> Self {
        Self {
            http,
            allowed_maps: None,
            id: None,
            name: None,
            last_shared: 0,
            next_share: 0,
            next_leave: 0,
            next_maps_request: 0,
            has_failed: false,
        }
    }

    /// Whether the server may currently know a position.
    pub fn is_sharing(&self) -> bool {
        self.id.is_some()
    }

    /// Shares the position if it is time to.
    pub fn share(&mut self, Sharing { game, map, shows_name }: &Sharing, now: u64) {
        if self.allowed_maps.is_none() && now >= self.next_maps_request {
            self.next_maps_request = now + INTERVAL;
            self.allowed_maps = self.load_allowed_maps();
        }

        let is_allowed = self.allowed_maps.as_ref().is_some_and(|maps| maps.contains(&game.map)) && !map.is_wvw();
        let Some(position) = map.to_continent(game.position).filter(|_| is_allowed) else {
            // Checked every time and not only when it is time to share, so that nobody stays
            // visible after entering WvW, for example.
            self.leave(now);
            return;
        };

        let name = shows_name.then(|| game.character.clone());
        if self.is_sharing() && name != self.name {
            // Start over with a new id. Otherwise a name would also reveal who the anonymous
            // player was before, or stay visible for a while after it was turned off.
            self.leave(now);
            if self.is_sharing() {
                return;
            }
            self.next_share = now;
        }

        if now < self.next_share {
            return;
        }
        let Some(id) = self.id.clone().or_else(random_id) else { return };

        let round = |value: f64| (value / GRID).round() * GRID;
        let mut content = json!({
            "id": id,
            "map": game.map,
            "x": round(position.x),
            "y": round(position.y),
            "profession": game.profession,
            "specialization": game.specialization,
            "mount": game.mount,
            "commander": game.is_commander,
        });
        if let Some(name) = &name {
            content["name"] = json!(name);
        }

        self.next_share = now + INTERVAL;
        self.last_shared = now;
        self.id = Some(id);
        self.name = name;
        self.send(POSITION_URL, &content);
    }

    /// Removes the player from the map. Does nothing if they are not on it.
    pub fn leave(&mut self, now: u64) {
        let Some(id) = self.id.clone().filter(|_| now >= self.next_leave) else { return };

        // If the server could not be reached, try again until it has forgotten the player anyway.
        if self.send(LEAVE_URL, &json!({ "id": id })) || now.saturating_sub(self.last_shared) >= SERVER_TIMEOUT {
            self.id = None;
        } else {
            self.next_leave = now + LEAVE_RETRY_DELAY;
        }
    }

    fn send(&mut self, url: &str, content: &Value) -> bool {
        let result = self.http.post(url, content);
        if let Err(error) = &result
            && !self.has_failed
        {
            crate::log!("Could not reach the live map: {error}");
        }
        self.has_failed = result.is_err();
        !self.has_failed
    }

    fn load_allowed_maps(&mut self) -> Option<HashSet<u32>> {
        let maps = self.http.get(MAPS_URL, None).map_err(|error| error.to_string());
        let maps = maps.and_then(|json| serde_json::from_str::<HashMap<u32, Value>>(&json).map_err(|e| e.to_string()));
        match maps {
            Ok(maps) => Some(maps.into_keys().collect()),
            Err(error) => {
                if !self.has_failed {
                    crate::log!("Could not load the maps of the live map: {error}");
                }
                self.has_failed = true;
                None
            }
        }
    }
}

fn random_id() -> Option<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::{at_continent, player, queensdale};
    use crate::http::tests::FakeHttp;

    fn start() -> (Arc<FakeHttp>, LiveMap) {
        let http =
            Arc::new(FakeHttp::default().answer(MAPS_URL, r#"{"15": {"name": "Queensdale", "rect": [0,0,1,1]}}"#));
        (http.clone(), LiveMap::new(http))
    }

    fn sharing(shows_name: bool) -> Sharing {
        let map = queensdale();
        Sharing { game: player(15, at_continent(&map, 44010.0, 29003.0, 12.0)), map: Arc::new(map), shows_name }
    }

    fn elsewhere(id: u32, region: u32) -> Sharing {
        let mut sharing = sharing(false);
        sharing.game.map = id;
        sharing.map = Arc::new(Map { id, region: Some(region), ..queensdale() });
        sharing
    }

    fn sent(http: &FakeHttp) -> Vec<Value> {
        let requests = http.requests.lock().unwrap();
        requests.iter().filter(|(url, _)| url == POSITION_URL).map(|(_, body)| body.clone()).collect()
    }

    #[test]
    fn sends_nothing_without_opt_in() {
        let (http, mut live_map) = start();
        (0..300).for_each(|now| live_map.leave(now));
        assert!(http.urls().is_empty());
    }

    #[test]
    fn sends_only_what_the_player_was_told() {
        let (http, mut live_map) = start();
        live_map.share(&sharing(false), 0);
        let sent = &sent(&http)[0];
        let mut keys: Vec<_> = sent.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["commander", "id", "map", "mount", "profession", "specialization", "x", "y"]);
        assert_eq!((&sent["x"], &sent["y"]), (&json!(44016.0), &json!(28992.0)));
        assert_eq!(sent["id"].as_str().unwrap().len(), 32);
    }

    #[test]
    fn sends_every_ten_seconds() {
        let (http, mut live_map) = start();
        (0..60).for_each(|now| live_map.share(&sharing(false), now));
        assert_eq!(sent(&http).len(), 6);
    }

    #[test]
    fn opting_out_removes_the_player_at_once_and_for_good() {
        let (http, mut live_map) = start();
        live_map.share(&sharing(false), 0);
        (1..200).for_each(|now| live_map.leave(now));
        assert_eq!(http.urls(), [MAPS_URL, POSITION_URL, LEAVE_URL]);
    }

    #[test]
    fn entering_wvw_removes_the_player_at_once() {
        let (http, mut live_map) = start();
        live_map.share(&sharing(false), 0);
        (1..60).for_each(|now| live_map.share(&elsewhere(38, 7), now));
        assert_eq!(http.urls(), [MAPS_URL, POSITION_URL, LEAVE_URL]);
    }

    #[test]
    fn never_shares_from_other_maps() {
        // WvW, WvW with a wrong list, a raid, the PvP lobby and a guild hall
        for (id, region) in [(38, 7), (15, 7), (1062, 10), (350, 2), (1215, 12)] {
            let (http, mut live_map) = start();
            (0..60).for_each(|now| live_map.share(&elsewhere(id, region), now));
            assert!(sent(&http).is_empty());
        }
        let (http, mut live_map) = start();
        live_map.share(&Sharing { map: Arc::new(Map::unknown(15)), ..sharing(false) }, 0);
        assert!(sent(&http).is_empty());
    }

    #[test]
    fn shares_nothing_if_the_list_of_maps_is_missing() {
        let (http, mut live_map) = start();
        http.broken.lock().unwrap().push("live-maps".into());
        (0..60).for_each(|now| live_map.share(&sharing(false), now));
        assert_eq!(http.urls(), [MAPS_URL; 6]);
    }

    #[test]
    fn turning_the_name_on_or_off_starts_over_at_once() {
        let (http, mut live_map) = start();
        [false, true, false].iter().zip(0..).for_each(|(&name, now)| live_map.share(&sharing(name), now));
        let sent = sent(&http);
        assert_eq!(
            sent.iter().map(|body| body["name"].as_str()).collect::<Vec<_>>(),
            [None, Some("Logan Thackeray"), None]
        );
        assert_eq!(sent.iter().map(|body| body["id"].as_str()).collect::<HashSet<_>>().len(), 3);
    }

    #[test]
    fn keeps_trying_to_leave() {
        let (http, mut live_map) = start();
        live_map.share(&sharing(false), 0);
        http.broken.lock().unwrap().push("leave".into());
        (1..10).for_each(|now| live_map.leave(now));
        assert!(live_map.is_sharing());
        assert_eq!(http.urls().iter().filter(|url| *url == LEAVE_URL).count(), 3);
        http.broken.lock().unwrap().clear();
        live_map.leave(10);
        assert!(!live_map.is_sharing());
    }
}
