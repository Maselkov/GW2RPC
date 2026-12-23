//! Maps, guild tags and regions from the API of the game. All times are in seconds.

use crate::game::{Bounds, Map, Poi, Point};
use crate::http::Http;
use crate::presence::{Account, percent_encode};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::Arc;

const API: &str = "https://api.guildwars2.com/v2";
const RETRY_DELAY: u64 = 30;
const ACCOUNT_REFRESH_INTERVAL: u64 = 20 * 60;

type Error = Box<dyn std::error::Error>;

fn get<T: DeserializeOwned>(http: &dyn Http, path: &str, api_key: Option<&str>) -> Result<T, Error> {
    let json = http.get(&format!("{API}/{path}"), api_key).map_err(|error| error.to_string())?;
    Ok(serde_json::from_str(&json)?)
}

pub struct Maps {
    http: Arc<dyn Http>,
    language: &'static str,
    /// With the time at which to try again, if a map could not be loaded.
    cache: HashMap<u32, (Arc<Map>, Option<u64>)>,
}

impl Maps {
    pub fn new(http: Arc<dyn Http>, language: &'static str) -> Self {
        Self { http, language, cache: HashMap::new() }
    }

    pub fn get(&mut self, id: u32, now: u64) -> Arc<Map> {
        if let Some((map, retry_at)) = self.cache.get(&id)
            && retry_at.is_none_or(|time| now < time)
        {
            return map.clone();
        }
        let (map, is_complete) = self.load(id).unwrap_or_else(|error| {
            crate::log!("Could not load map {id}: {error}");
            (Map::unknown(id), false)
        });
        let map = Arc::new(map);
        self.cache.insert(id, (map.clone(), (!is_complete).then_some(now + RETRY_DELAY)));
        map
    }

    fn load(&self, id: u32) -> Result<(Map, bool), Error> {
        #[derive(Deserialize)]
        struct Response {
            name: String,
            region_id: Option<u32>,
            continent_id: Option<u32>,
            default_floor: Option<i32>,
            /// South-west and north-east corner.
            map_rect: [[f64; 2]; 2],
            /// North-west and south-east corner.
            continent_rect: [[f64; 2]; 2],
        }
        #[derive(Deserialize)]
        struct OnContinent {
            #[serde(default)]
            points_of_interest: HashMap<String, PoiResponse>,
        }
        #[derive(Deserialize)]
        struct PoiResponse {
            name: Option<String>,
            chat_link: String,
            coord: [f64; 2],
        }

        let map: Response = get(&*self.http, &format!("maps/{id}?lang={}", self.language), None)?;
        let ([[west, _], [_, north]], [[x, y], _]) = (map.map_rect, map.continent_rect);
        let mut result = Map {
            id,
            name: map.name,
            region: map.region_id,
            bounds: Some(Bounds { on_continent: Point { x, y }, on_map: Point { x: west, y: north } }),
            pois: Vec::new(),
        };

        let (Some(continent), Some(floor), Some(region)) = (map.continent_id, map.default_floor, map.region_id) else {
            return Ok((result, true));
        };
        let path =
            format!("{API}/continents/{continent}/floors/{floor}/regions/{region}/maps/{id}?lang={}", self.language);
        match self.http.get(&path, None) {
            Ok(json) => {
                let pois = serde_json::from_str::<OnContinent>(&json)?.points_of_interest;
                result.pois = pois
                    .into_values()
                    .filter_map(|poi| {
                        let [x, y] = poi.coord;
                        let name = poi.name.filter(|name| !name.is_empty())?;
                        Some(Poi { name, chat_link: poi.chat_link, position: Point { x, y } })
                    })
                    .collect();
                Ok((result, true))
            }
            // Many instances are not part of a continent. The API answers 404 for most of them, but
            // 400 for some, such as Mistlock Sanctuary, whose region is not on the floor that it lists.
            Err(error) if matches!(error.status, Some(400 | 404)) => Ok((result, true)),
            Err(error) => {
                crate::log!("Could not load the points of interest of map {id}: {error}");
                Ok((result, false))
            }
        }
    }
}

pub struct Accounts {
    http: Arc<dyn Http>,
    /// The key that was used last comes first.
    api_keys: Vec<String>,
    character: String,
    current: Account,
    refresh_at: u64,
}

impl Accounts {
    pub fn new(http: Arc<dyn Http>, api_keys: Vec<String>) -> Self {
        Self { http, api_keys, character: String::new(), current: Account::default(), refresh_at: 0 }
    }

    pub fn get(&mut self, character: &str, now: u64) -> &Account {
        if self.api_keys.is_empty() || (self.character == character && now < self.refresh_at) {
            return &self.current;
        }
        if self.character != character {
            // Never show the guild of one character on another.
            self.current = Account::default();
            self.character = character.to_owned();
        }
        match self.load(character) {
            Ok(account) => {
                self.current = account;
                self.refresh_at = now + ACCOUNT_REFRESH_INTERVAL;
            }
            Err(error) => {
                crate::log!("Could not load the account: {error}");
                self.refresh_at = now + RETRY_DELAY;
            }
        }
        &self.current
    }

    fn load(&mut self, character: &str) -> Result<Account, Error> {
        #[derive(Deserialize)]
        struct Core {
            guild: Option<String>,
        }
        #[derive(Deserialize)]
        struct AccountResponse {
            world: u32,
        }
        #[derive(Deserialize)]
        struct Guild {
            tag: String,
        }

        let path = format!("characters/{}/core", percent_encode(character));
        let mut last_error = "no key".into();
        for index in 0..self.api_keys.len() {
            let key = self.api_keys[index].clone();
            let core: Core = match get(&*self.http, &path, Some(&key)) {
                Ok(core) => core,
                Err(error) => {
                    last_error = error;
                    continue;
                }
            };
            self.api_keys.swap(0, index);

            let world = get::<AccountResponse>(&*self.http, "account", Some(&key)).map(|account| account.world);
            let guild =
                core.guild.map(|id| get::<Guild>(&*self.http, &format!("guild/{id}"), Some(&key))).transpose()?;
            return Ok(Account {
                guild_tag: guild.map(|guild| guild.tag),
                region: match world.unwrap_or_default() / 1000 {
                    1 => Some("NA"),
                    2 => Some("EU"),
                    _ => None,
                },
            });
        }
        Err(last_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::queensdale;
    use crate::http::tests::FakeHttp;

    const MAP: &str = "https://api.guildwars2.com/v2/maps/15?lang=de";
    const POIS: &str = "https://api.guildwars2.com/v2/continents/1/floors/1/regions/4/maps/15?lang=de";
    const MAP_JSON: &str = r#"{"id":15,"name":"Königintal","region_id":4,"continent_id":1,"default_floor":1,
        "map_rect":[[-43008,-27648],[43008,30720]],"continent_rect":[[42624,28032],[46208,30464]]}"#;

    #[test]
    fn loads_a_map_once() {
        let pois = r#"{"points_of_interest":{"1":{"name":"Claypool","coord":[43000,28100],"chat_link":"[&BPgAAAA=]"},
            "2":{"coord":[1,1],"chat_link":"[&x]"}}}"#;
        let http = Arc::new(FakeHttp::default().answer(MAP, MAP_JSON).answer(POIS, pois));
        let mut maps = Maps::new(http.clone(), "de");
        let map = maps.get(15, 0);
        maps.get(15, 9999);
        assert_eq!((map.name.as_str(), map.bounds, map.pois.len()), ("Königintal", queensdale().bounds, 1));
        assert_eq!(http.urls(), [MAP, POIS]);
    }

    #[test]
    fn tries_again_after_a_failure() {
        let http = Arc::new(FakeHttp::default().answer(MAP, MAP_JSON));
        let mut maps = Maps::new(http.clone(), "de");
        http.broken.lock().unwrap().push("/v2/".into());
        assert_eq!(*maps.get(15, 0), Map::unknown(15));
        http.broken.lock().unwrap().clear();
        assert_eq!(maps.get(15, 29).name, "Tyria");
        assert_eq!(maps.get(15, 30).name, "Königintal");
        maps.get(15, 9999);
        assert_eq!(http.urls().len(), 3, "a missing list of points of interest is final");
    }

    #[test]
    fn finds_the_guild_of_a_character() {
        let api = |path: &str| format!("https://api.guildwars2.com/v2/{path}");
        let http = Arc::new(
            FakeHttp::default()
                .answer(&api("characters/N%C3%A8evo/core"), r#"{"name":"Nèevo","guild":"ABC"}"#)
                .answer(&api("account"), r#"{"world":2206}"#)
                .answer(&api("guild/ABC"), r#"{"tag":"SER"}"#),
        );
        let mut accounts = Accounts::new(http.clone(), vec!["key".into()]);
        assert_eq!(*accounts.get("Nèevo", 0), Account { guild_tag: Some("SER".into()), region: Some("EU") });
        accounts.get("Nèevo", 1199);
        assert_eq!(http.urls().len(), 3);
        assert_eq!(*accounts.get("Other", 1200), Account::default());

        let mut without_key = Accounts::new(http.clone(), vec![]);
        without_key.get("Nèevo", 0);
        assert_eq!(http.urls().len(), 4);
    }
}
