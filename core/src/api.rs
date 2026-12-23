//! Maps and account details from the Guild Wars 2 API.

use crate::{
    game::{AccountDetails, MapBounds, MapDetails, Point, PointOfInterest, region_of_world},
    http::{Http, HttpError},
    presence::url_encode,
};
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

const API: &str = "https://api.guildwars2.com/v2";

fn fetch<T: DeserializeOwned>(
    http: &dyn Http,
    path: &str,
    api_key: Option<&str>,
) -> Result<T, HttpError> {
    let json = http.get(&format!("{API}/{path}"), api_key)?;
    serde_json::from_str(&json)
        .map_err(|e| HttpError::Failed(format!("the answer was not understood: {e}")))
}

/// Provides maps and their points of interest.
#[derive(Default)]
pub struct MapService {
    /// By language and map id. Incomplete entries are loaded again at the given time.
    cache: HashMap<(&'static str, i32), (MapDetails, Option<Instant>)>,
}

impl MapService {
    const RETRY_DELAY: Duration = Duration::from_secs(30);

    pub fn get(
        &mut self,
        http: &dyn Http,
        id: i32,
        language: &'static str,
        now: Instant,
    ) -> &MapDetails {
        let key = (language, id);

        let is_current = self
            .cache
            .get(&key)
            .is_some_and(|(_, retry_at)| retry_at.is_none_or(|at| now < at));

        if !is_current {
            let (map, is_complete) = Self::load(http, id, language);
            let retry_at = (!is_complete).then(|| now + Self::RETRY_DELAY);
            self.cache.insert(key, (map, retry_at));
        }

        &self.cache[&key].0
    }

    /// The map, if it was loaded before. Makes no request.
    pub fn known(&self, id: i32, language: &'static str) -> Option<&MapDetails> {
        self.cache.get(&(language, id)).map(|(map, _)| map)
    }

    fn load(http: &dyn Http, id: i32, language: &str) -> (MapDetails, bool) {
        let map: ApiMap = match fetch(http, &format!("maps/{id}?lang={language}"), None) {
            Ok(map) => map,
            Err(e) => {
                log::warn!("Could not load map {id}: {e}");
                return (MapDetails::unknown(id), false);
            }
        };

        let (points_of_interest, is_complete) = Self::load_points_of_interest(http, &map, language);

        // The rectangles are given as the north-west and south-east corner on the continent,
        // but as the south-west and north-east corner on the map.
        let [[continent_west, continent_north], _] = map.continent_rect;
        let [[map_west, _], [_, map_north]] = map.map_rect;

        let details = MapDetails {
            id,
            name: map.name,
            region_id: map.region_id,
            bounds: Some(MapBounds {
                continent_north_west: Point::new(continent_west, continent_north),
                map_north_west: Point::new(map_west, map_north),
            }),
            points_of_interest,
        };

        (details, is_complete)
    }

    fn load_points_of_interest(
        http: &dyn Http,
        map: &ApiMap,
        language: &str,
    ) -> (Vec<PointOfInterest>, bool) {
        let (Some(continent), Some(region)) = (map.continent_id, map.region_id) else {
            return (Vec::new(), true);
        };

        let path = format!(
            "continents/{continent}/floors/{}/regions/{region}/maps/{}?lang={language}",
            map.default_floor, map.id
        );

        match fetch::<ApiContinentMap>(http, &path, None) {
            Ok(on_continent) => (on_continent.into_points_of_interest(), true),
            // Many instances are not part of a continent. For some, the API does not even accept
            // the region or floor that it gave itself.
            Err(HttpError::Status(400 | 404)) => (Vec::new(), true),
            Err(e) => {
                log::warn!(
                    "Could not load the points of interest of map {}: {e}",
                    map.id
                );
                (Vec::new(), false)
            }
        }
    }
}

#[derive(Deserialize)]
struct ApiMap {
    id: i32,
    name: String,
    #[serde(default)]
    default_floor: i32,
    region_id: Option<i32>,
    continent_id: Option<i32>,
    map_rect: [[f64; 2]; 2],
    continent_rect: [[f64; 2]; 2],
}

#[derive(Deserialize)]
struct ApiContinentMap {
    #[serde(default)]
    points_of_interest: HashMap<String, ApiPointOfInterest>,
}

#[derive(Deserialize)]
struct ApiPointOfInterest {
    #[serde(default)]
    name: String,
    #[serde(default)]
    chat_link: String,
    coord: [f64; 2],
}

impl ApiContinentMap {
    fn into_points_of_interest(self) -> Vec<PointOfInterest> {
        self.points_of_interest
            .into_values()
            .filter(|poi| !poi.name.is_empty())
            .map(|poi| PointOfInterest {
                name: poi.name,
                chat_link: poi.chat_link,
                coordinates: Point::new(poi.coord[0], poi.coord[1]),
            })
            .collect()
    }
}

/// How well the API key works, for the options.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ApiKeyStatus {
    /// There is no key, or it was not tried yet.
    #[default]
    Unknown,
    Works,
    Invalid,
    MissingCharacters,
    OtherAccount,
    Unavailable,
}

/// Provides the guild tag and region.
#[derive(Default)]
pub struct AccountService {
    character: String,
    api_keys: Vec<String>,
    details: AccountDetails,
    status: ApiKeyStatus,
    refresh_at: Option<Instant>,
}

impl AccountService {
    const REFRESH_INTERVAL: Duration = Duration::from_secs(20 * 60);
    const RETRY_DELAY: Duration = Duration::from_secs(60);

    pub fn status(&self) -> ApiKeyStatus {
        self.status
    }

    pub fn get(
        &mut self,
        http: &dyn Http,
        character: &str,
        api_keys: &[&str],
        now: Instant,
    ) -> &AccountDetails {
        if self.character != character || self.api_keys != api_keys {
            // Never show one character's guild on another.
            *self = Self {
                character: character.into(),
                api_keys: api_keys.iter().map(|&key| key.to_owned()).collect(),
                ..Self::default()
            };
        }

        if !api_keys.is_empty() && self.refresh_at.is_none_or(|at| now >= at) {
            let delay = match Self::load(http, character, api_keys) {
                Ok((details, status)) => {
                    self.details = details;
                    self.status = status;
                    Self::REFRESH_INTERVAL
                }
                Err(e) => {
                    log::warn!("Could not load account details: {e}");
                    self.status = match e {
                        HttpError::Status(401 | 403) => ApiKeyStatus::Invalid,
                        _ => ApiKeyStatus::Unavailable,
                    };
                    Self::RETRY_DELAY
                }
            };

            self.refresh_at = Some(now + delay);
        }

        &self.details
    }

    /// Uses the key of the account that has the character. If there is none, a temporary problem
    /// says the most, because that key could be the right one, and an invalid key the least.
    fn load(
        http: &dyn Http,
        character: &str,
        keys: &[&str],
    ) -> Result<(AccountDetails, ApiKeyStatus), HttpError> {
        let importance = |result: &Result<_, HttpError>| match result {
            Err(HttpError::Status(401 | 403)) => 0,
            Ok(_) => 1,
            Err(_) => 2,
        };
        let mut best = Err(HttpError::Status(401));

        for key in keys {
            let result = Self::load_with_key(http, character, key);

            if matches!(result, Ok((_, ApiKeyStatus::Works))) {
                return result;
            }
            if importance(&result) > importance(&best) {
                best = result;
            }
        }

        best
    }

    fn load_with_key(
        http: &dyn Http,
        character: &str,
        key: &str,
    ) -> Result<(AccountDetails, ApiKeyStatus), HttpError> {
        let account: ApiAccount = fetch(http, "account", Some(key))?;

        let mut details = AccountDetails {
            region: account.world.and_then(region_of_world),
            guild_tag: None,
        };

        let path = format!("characters/{}/core", url_encode(character));
        let core: ApiCharacter = match fetch(http, &path, Some(key)) {
            Ok(core) => core,
            Err(HttpError::Status(403)) => return Ok((details, ApiKeyStatus::MissingCharacters)),
            // The region is that of another account as well.
            Err(HttpError::Status(404)) => {
                return Ok((AccountDetails::default(), ApiKeyStatus::OtherAccount));
            }
            Err(e) => return Err(e),
        };

        if let Some(guild) = core.guild.filter(|id| !id.is_empty()) {
            let guild: ApiGuild = fetch(http, &format!("guild/{}", url_encode(&guild)), None)?;
            details.guild_tag = Some(guild.tag);
        }

        Ok((details, ApiKeyStatus::Works))
    }
}

#[derive(Deserialize)]
struct ApiAccount {
    world: Option<i32>,
}

#[derive(Deserialize)]
struct ApiCharacter {
    guild: Option<String>,
}

#[derive(Deserialize)]
struct ApiGuild {
    tag: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data::{FakeHttp, queensdale};

    const MAP: &str = "https://api.guildwars2.com/v2/maps/15?lang=en";
    const FLOOR: &str =
        "https://api.guildwars2.com/v2/continents/1/floors/1/regions/4/maps/15?lang=en";
    const ACCOUNT: &str = "https://api.guildwars2.com/v2/account";
    const CHARACTER: &str = "https://api.guildwars2.com/v2/characters/Logan%20Thackeray/core";
    const GUILD: &str = "https://api.guildwars2.com/v2/guild/4BBB52AA";

    const MAP_JSON: &str = r#"{"id":15,"name":"Queensdale","default_floor":1,"region_id":4,
        "continent_id":1,"map_rect":[[-43008,-27648],[43008,30720]],
        "continent_rect":[[42624,28032],[46208,30464]]}"#;

    fn seconds(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    #[test]
    fn map_is_loaded_once() {
        let http = FakeHttp::default();
        http.respond(MAP, Ok(MAP_JSON));
        http.respond(
            FLOOR,
            Ok(r#"{"points_of_interest":{
                "1":{"name":"Claypool","type":"waypoint","coord":[43000,28100],"chat_link":"[&BPgAAAA=]"},
                "2":{"type":"vista","coord":[43001,28101],"chat_link":"[&BPkAAAA=]"}}}"#),
        );

        let (mut maps, now) = (MapService::default(), Instant::now());
        let map = maps.get(&http, 15, "en", now).clone();

        assert_eq!(map.name, "Queensdale");
        assert_eq!(map.bounds, queensdale().bounds);
        assert_eq!(map.points_of_interest.len(), 1);
        assert_eq!(map.points_of_interest[0].chat_link, "[&BPgAAAA=]");

        maps.get(&http, 15, "en", now + seconds(100_000));
        assert_eq!(http.request_count(), 2);
    }

    #[test]
    fn unavailable_map_is_tried_again() {
        let http = FakeHttp::default();
        http.respond(MAP, Err(HttpError::Status(503)));

        let (mut maps, now) = (MapService::default(), Instant::now());
        assert_eq!(maps.get(&http, 15, "en", now), &MapDetails::unknown(15));

        http.respond(MAP, Ok(MAP_JSON));
        assert_eq!(maps.get(&http, 15, "en", now + seconds(29)).name, "Tyria");
        assert_eq!(
            maps.get(&http, 15, "en", now + seconds(30)).name,
            "Queensdale"
        );
    }

    #[test]
    fn instances_have_no_points_of_interest() {
        for (error, requests) in [(404, 2), (400, 2), (503, 4)] {
            let http = FakeHttp::default();
            http.respond(MAP, Ok(MAP_JSON));
            http.respond(FLOOR, Err(HttpError::Status(error)));

            let (mut maps, now) = (MapService::default(), Instant::now());
            assert_eq!(maps.get(&http, 15, "en", now).name, "Queensdale");

            // Only an outage is worth another try.
            maps.get(&http, 15, "en", now + seconds(100));
            assert_eq!(http.request_count(), requests, "{error}");
        }
    }

    #[test]
    fn guild_tag_and_region_are_loaded() {
        let http = FakeHttp::default();
        http.respond(ACCOUNT, Ok(r#"{"world":2206}"#));
        http.respond(
            CHARACTER,
            Ok(r#"{"name":"Logan Thackeray","guild":"4BBB52AA"}"#),
        );
        http.respond(GUILD, Ok(r#"{"name":"Seraph","tag":"SER"}"#));

        let (mut accounts, now) = (AccountService::default(), Instant::now());
        let expected = AccountDetails {
            guild_tag: Some("SER".into()),
            region: Some("EU"),
        };

        assert_eq!(
            accounts.get(&http, "Logan Thackeray", &["K"], now),
            &expected
        );
        assert_eq!(accounts.status(), ApiKeyStatus::Works);

        accounts.get(&http, "Logan Thackeray", &["K"], now + seconds(1199));
        assert_eq!(http.request_count(), 3);

        // An outage does not remove what is already known.
        http.respond(ACCOUNT, Err(HttpError::Status(503)));
        let details = accounts.get(&http, "Logan Thackeray", &["K"], now + seconds(1200));
        assert_eq!(details, &expected);
        assert_eq!(accounts.status(), ApiKeyStatus::Unavailable);

        // A different character or key starts over.
        assert_eq!(
            accounts.get(&http, "Logan Thackeray", &[], now + seconds(1201)),
            &AccountDetails::default()
        );
        assert_eq!(accounts.status(), ApiKeyStatus::Unknown);
    }

    #[test]
    fn the_key_of_the_right_account_is_used() {
        /// Knows two accounts. Only the second one has the character.
        struct TwoAccounts;

        impl Http for TwoAccounts {
            fn get(&self, url: &str, api_key: Option<&str>) -> Result<String, HttpError> {
                match (url, api_key) {
                    (ACCOUNT, Some("A")) => Ok(r#"{"world":1001}"#.into()),
                    (ACCOUNT, Some("B")) => Ok(r#"{"world":2206}"#.into()),
                    (CHARACTER, Some("B")) => Ok(r#"{"guild":"4BBB52AA"}"#.into()),
                    (GUILD, _) => Ok(r#"{"tag":"SER"}"#.into()),
                    (_, Some("slow")) => Err(HttpError::Status(503)),
                    (_, Some("invalid")) => Err(HttpError::Status(401)),
                    _ => Err(HttpError::Status(404)),
                }
            }

            fn post_json(&self, _: &str, _: &str) -> Result<(), HttpError> {
                unreachable!()
            }
        }

        let mut accounts = AccountService::default();
        let details = accounts.get(&TwoAccounts, "Logan Thackeray", &["A", "B"], Instant::now());
        assert_eq!(details.guild_tag.as_deref(), Some("SER"));
        assert_eq!(details.region, Some("EU"));
        assert_eq!(accounts.status(), ApiKeyStatus::Works);

        for (keys, status) in [
            (["invalid", "A"], ApiKeyStatus::OtherAccount),
            (["A", "invalid"], ApiKeyStatus::OtherAccount),
            (["A", "slow"], ApiKeyStatus::Unavailable),
            (["invalid", "invalid"], ApiKeyStatus::Invalid),
        ] {
            accounts.get(&TwoAccounts, "Logan Thackeray", &keys, Instant::now());
            assert_eq!(accounts.status(), status);
        }
    }

    #[test]
    fn problems_with_the_key_are_reported() {
        for (account, character, status, region) in [
            (
                Err(HttpError::Status(401)),
                Ok("{}"),
                ApiKeyStatus::Invalid,
                None,
            ),
            (
                Ok(r#"{"world":1001}"#),
                Err(HttpError::Status(403)),
                ApiKeyStatus::MissingCharacters,
                Some("NA"),
            ),
            (
                Ok(r#"{"world":1001}"#),
                Err(HttpError::Status(404)),
                ApiKeyStatus::OtherAccount,
                None,
            ),
            (
                Ok(r#"{"world":1001}"#),
                Ok(r#"{"guild":null}"#),
                ApiKeyStatus::Works,
                Some("NA"),
            ),
        ] {
            let http = FakeHttp::default();
            http.respond(ACCOUNT, account);
            http.respond(CHARACTER, character);

            let mut accounts = AccountService::default();
            let details = accounts.get(&http, "Logan Thackeray", &["K"], Instant::now());

            assert_eq!(details.region, region);
            assert_eq!(details.guild_tag, None);
            assert_eq!(accounts.status(), status);
        }
    }
}
