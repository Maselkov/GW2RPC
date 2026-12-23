//! Brings everything that others can see up to date with the game.

use crate::{
    Client,
    announcer::RaidAnnouncer,
    api::{AccountService, ApiKeyStatus, MapService},
    discord::DiscordClient,
    game::GameSnapshot,
    http::Http,
    live_map::LiveMap,
    localization::Localizer,
    presence::{ActivityTimer, Presence, Scene},
    registry::Registry,
    settings::Settings,
};
use std::time::{Instant, SystemTime};

/// What the user can be told about the connections.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Status {
    pub is_connected: bool,
    pub api_key: ApiKeyStatus,
    /// Whether the live map may currently show the player.
    pub is_sharing: bool,
}

pub struct Updater {
    client: Client,
    http: Box<dyn Http>,
    registry: Registry,
    discord: DiscordClient,
    text: Localizer,
    maps: MapService,
    account: AccountService,
    announcer: RaidAnnouncer,
    live_map: LiveMap,
    timer: ActivityTimer,
}

impl Updater {
    pub fn new(client: Client, http: Box<dyn Http>, discord: DiscordClient) -> Self {
        Self {
            client,
            registry: Registry::load(&*http),
            http,
            discord,
            text: Localizer::new(Default::default()),
            maps: MapService::default(),
            account: AccountService::default(),
            announcer: RaidAnnouncer::default(),
            live_map: LiveMap::default(),
            timer: ActivityTimer::default(),
        }
    }

    /// `game` is empty in character selection and loading screens.
    pub fn update(&mut self, game: Option<&GameSnapshot>, settings: &Settings) -> Status {
        if self.text.language != settings.language {
            self.text = Localizer::new(settings.language);
        }

        // First of all, so that nothing below can delay it.
        self.update_live_map(game, settings);

        match game {
            Some(game) => self.update_in_game(game, settings),
            None => show(
                &mut self.discord,
                &Presence::not_in_game(self.client.name, &self.text),
                settings,
            ),
        }

        Status {
            is_connected: self.discord.is_connected(),
            api_key: self.account.status(),
            is_sharing: self.live_map.is_sharing(),
        }
    }

    /// Removes everything that others can see, because the game or the program ends.
    pub fn hide(&mut self) {
        self.discord.hide();
        self.live_map.leave(&*self.http, Instant::now());
    }

    fn update_live_map(&mut self, game: Option<&GameSnapshot>, settings: &Settings) {
        let (http, now) = (&*self.http, Instant::now());

        if !settings.share_position {
            self.live_map.leave(http, now);
        } else if let Some(game) = game {
            // Uses only what is already known. Loading the map first could take so long that the
            // player has turned sharing off again.
            let map = self.maps.known(game.map_id, settings.language.api_code());
            self.live_map
                .share(http, game, map, settings.share_name, now);
        }
    }

    fn update_in_game(&mut self, game: &GameSnapshot, settings: &Settings) {
        let Self {
            http,
            registry,
            text,
            ..
        } = self;
        let http = &**http;

        let language = settings.language.api_code();
        let map = self.maps.get(http, game.map_id, language, Instant::now());

        let account = self.account.get(
            http,
            &game.character_name,
            &settings.api_keys(),
            Instant::now(),
        );

        let scene = Scene::describe(game, map, registry, settings, text);

        let started_at = self.timer.start(
            &game.character_name,
            game.map_id,
            scene.encounter_id.as_deref(),
            SystemTime::now(),
        );

        let presence =
            Presence::in_game(game, &scene, account, started_at, registry, settings, text);
        show(&mut self.discord, &presence, settings);

        self.announcer
            .update(http, game, map, &scene, registry, settings, text);
    }
}

/// The raid announcer keeps working while the presence is turned off.
fn show(discord: &mut DiscordClient, presence: &Presence, settings: &Settings) {
    if settings.show_status {
        discord.show(presence, Instant::now());
    } else {
        discord.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::Position,
        http::HttpError,
        test_data::{FakeHttp, player},
    };
    use std::rc::Rc;

    const MAPS: &str = "https://gw2rpc.info/data/live-maps.json";
    const QUEENSDALE: &str = r#"{"id":15,"name":"Queensdale","default_floor":1,"region_id":4,"continent_id":1,
        "map_rect":[[-43008,-27648],[43008,30720]],"continent_rect":[[42624,28032],[46208,30464]]}"#;

    impl Http for Rc<FakeHttp> {
        fn get(&self, url: &str, api_key: Option<&str>) -> Result<String, HttpError> {
            (**self).get(url, api_key)
        }

        fn post_json(&self, url: &str, body: &str) -> Result<(), HttpError> {
            (**self).post_json(url, body)
        }
    }

    fn setup() -> (Rc<FakeHttp>, Updater) {
        let http = Rc::new(FakeHttp::default());
        http.respond(MAPS, Ok(r#"{"15":{}}"#));
        http.respond(
            "https://api.guildwars2.com/v2/maps/15?lang=en",
            Ok(QUEENSDALE),
        );

        let client = Client {
            name: "GW2RPC",
            user_agent: "GW2RPC-Test",
        };
        let discord = DiscordClient::new(Box::new(|| None));
        let updater = Updater::new(client, Box::new(http.clone()), discord);
        (http, updater)
    }

    fn game() -> GameSnapshot {
        GameSnapshot {
            position: Position::default(),
            ..player()
        }
    }

    fn live_map_requests(http: &FakeHttp) -> usize {
        let gets = http.requests.borrow();
        let posts = http.posts.borrow();
        gets.iter()
            .chain(posts.iter().map(|(url, _)| url))
            .filter(|url| url.contains("live"))
            .count()
    }

    #[test]
    fn never_contacts_the_live_map_unless_turned_on() {
        let (http, mut updater) = setup();

        for _ in 0..5 {
            let status = updater.update(Some(&game()), &Settings::default());
            assert!(!status.is_sharing);
        }
        updater.update(None, &Settings::default());
        updater.hide();

        assert_eq!(live_map_requests(&http), 0);
    }

    #[test]
    fn turning_the_live_map_off_or_quitting_removes_the_player() {
        let sharing = Settings {
            share_position: true,
            ..Settings::default()
        };

        for is_quitting in [false, true] {
            let (http, mut updater) = setup();
            for _ in 0..3 {
                updater.update(Some(&game()), &sharing);
            }
            assert!(updater.live_map.is_sharing());

            if is_quitting {
                updater.hide();
            } else {
                updater.update(Some(&game()), &Settings::default());
            }

            assert!(!updater.live_map.is_sharing());
            let posts = http.posts.borrow();
            let last = &posts.last().unwrap().0;
            assert_eq!(last, "https://gw2rpc.info/api/live/leave");
        }
    }
}
