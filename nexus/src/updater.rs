//! Brings Discord up to date with the game.

use crate::{
    announcer::RaidAnnouncer,
    api::{AccountService, ApiKeyStatus, MapService},
    discord::DiscordClient,
    game::GameSnapshot,
    http::Http,
    localization::Localizer,
    presence::{ActivityTimer, Presence, Scene},
    registry::Registry,
    settings::Settings,
};
use std::time::{Instant, SystemTime};

/// What the options show about the addon's connections.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Status {
    pub is_connected: bool,
    pub api_key: ApiKeyStatus,
}

pub struct Updater {
    http: Box<dyn Http>,
    registry: Registry,
    discord: DiscordClient,
    text: Localizer,
    maps: MapService,
    account: AccountService,
    announcer: RaidAnnouncer,
    timer: ActivityTimer,
}

impl Updater {
    pub fn new(http: Box<dyn Http>, discord: DiscordClient) -> Self {
        Self {
            registry: Registry::load(&*http),
            http,
            discord,
            text: Localizer::new(Default::default()),
            maps: MapService::default(),
            account: AccountService::default(),
            announcer: RaidAnnouncer::default(),
            timer: ActivityTimer::default(),
        }
    }

    /// `game` is empty in character selection and loading screens.
    pub fn update(&mut self, game: Option<&GameSnapshot>, settings: &Settings) -> Status {
        if self.text.language != settings.language {
            self.text = Localizer::new(settings.language);
        }

        match game {
            Some(game) => self.update_in_game(game, settings),
            None => show(
                &mut self.discord,
                &Presence::not_in_game(&self.text),
                settings,
            ),
        }

        Status {
            is_connected: self.discord.is_connected(),
            api_key: self.account.status(),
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
            settings.api_key(),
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
