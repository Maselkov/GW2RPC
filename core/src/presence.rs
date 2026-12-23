//! Turns the state of the game into the texts and images shown on Discord.

use crate::{
    game::{AccountDetails, GameSnapshot, Group, MapDetails, PointOfInterest},
    localization::Localizer,
    registry::{DEFAULT_IMAGE, Fractal, Registry},
    settings::Settings,
};
use std::time::SystemTime;

const JADE_BOT: &str = "Jade Bot";
const LOGO_ICON: &str = "gw2rpclogo";
const FRACTALS_NAME: &str = "Fractals of the Mists";
const FRACTALS_IMAGE: &str = "fotm";

/// Where the player is and what they are doing there.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub state: String,
    pub image: String,
    pub image_text: String,
    /// Identifies the current boss or event, if there is one.
    pub encounter_id: Option<String>,
    pub closest_point_of_interest: Option<PointOfInterest>,
}

impl Scene {
    pub fn describe(
        game: &GameSnapshot,
        map: &MapDetails,
        registry: &Registry,
        settings: &Settings,
        text: &Localizer,
    ) -> Self {
        if let Some(fractal) = registry.fractal(map.id) {
            return Self::in_fractal(game, fractal, text);
        }

        if map.is_fractal() {
            return Self {
                state: format!("{}{}", text.get("in "), text.get(FRACTALS_NAME)),
                image: FRACTALS_IMAGE.into(),
                image_text: text.get(FRACTALS_NAME).into(),
                ..Self::default()
            };
        }

        if registry.raid(map.id).is_some() {
            return Self::in_encounter(game, map, registry, text)
                .unwrap_or_else(|| Self::on_map(game, map, registry, settings, text));
        }

        let mut scene = Self::on_map(game, map, registry, settings, text);

        let may_show_poi = settings.show_point_of_interest
            && (settings.show_point_of_interest_in_wvw || !map.is_wvw());

        if may_show_poi && let Some(poi) = map.closest_point_of_interest(game.position) {
            scene.image_text += text.get(" near ");
            scene.image_text += &poi.name;
            scene.closest_point_of_interest = Some(poi.clone());
        }

        scene
    }

    fn in_fractal(game: &GameSnapshot, fractal: &Fractal, text: &Localizer) -> Self {
        let name = text.get(&fractal.name);
        let image_text = text.get(FRACTALS_NAME).into();

        match fractal.boss_at(game.position) {
            Some(boss) => Self {
                state: format!(
                    "{}{} {}{name}",
                    text.get("fighting "),
                    text.get(&boss.name),
                    text.get("in ")
                ),
                image: boss.image(),
                image_text,
                encounter_id: Some(boss.name.clone()),
                ..Self::default()
            },
            None => Self {
                state: format!("{}{}: {name}", text.get("in "), text.get("fractal")),
                image: FRACTALS_IMAGE.into(),
                image_text,
                ..Self::default()
            },
        }
    }

    fn in_encounter(
        game: &GameSnapshot,
        map: &MapDetails,
        registry: &Registry,
        text: &Localizer,
    ) -> Option<Self> {
        let here = map.to_continent(game.position)?;

        // Where areas overlap, the registry lists the more specific one last.
        let encounter = registry
            .raid(map.id)?
            .iter()
            .rfind(|encounter| encounter.contains(here, game.position.height))?;

        let name = readable_name(&encounter.id);
        let name = text.get(&name);
        let action = if encounter.is_boss() {
            "fighting "
        } else {
            "completing "
        };

        Some(Self {
            state: format!("{}{name}", text.get(action)),
            image: encounter.id.clone(),
            image_text: format!("{name} - {}", map.name),
            encounter_id: Some(encounter.id.clone()),
            ..Self::default()
        })
    }

    fn on_map(
        game: &GameSnapshot,
        map: &MapDetails,
        registry: &Registry,
        settings: &Settings,
        text: &Localizer,
    ) -> Self {
        let mut state = format!("{}{}", text.get("in "), map.name);

        if settings.show_mount
            && let Some(mount) = registry.mount(game.mount_id)
        {
            state = format!("{} {} {state}", text.get("on"), text.get(mount));
        }

        Self {
            state,
            image: registry.map_image(map.id, map.region_id),
            image_text: map.name.clone(),
            ..Self::default()
        }
    }
}

fn readable_name(id: &str) -> String {
    let words = id.split('_').filter(|word| !word.is_empty()).map(|word| {
        if matches!(word, "of" | "the" | "in") {
            return word.to_owned();
        }

        let mut chars = word.chars();
        chars
            .next()
            .map(|first| first.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    });

    words.collect::<Vec<String>>().join(" ")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    pub label: String,
    pub url: String,
}

/// Everything shown on Discord. Compared by value to detect changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Presence {
    pub details: String,
    pub state: String,
    pub large_image: String,
    pub large_text: String,
    pub small_image: String,
    pub small_text: String,
    pub started_at: Option<SystemTime>,
    pub group: Option<Group>,
    pub button: Option<Button>,
}

impl Presence {
    pub fn in_game(
        game: &GameSnapshot,
        scene: &Scene,
        account: &AccountDetails,
        started_at: SystemTime,
        registry: &Registry,
        settings: &Settings,
        text: &Localizer,
    ) -> Self {
        let race = registry.race(game.race_id).unwrap_or_default();
        let specialization = registry.specialization(game.specialization_id, game.profession_id);
        let show_commander = settings.show_commander_tag && game.is_commander;

        let guild_tag = match &account.guild_tag {
            Some(tag) if settings.show_guild_tag => format!(" [{tag}]"),
            _ => String::new(),
        };

        let mut details = format!("{}{guild_tag}", game.character_name);
        if show_commander {
            details = format!("{}: {details}", text.get("Commander"));
        }
        if game.is_in_combat {
            details += " ⚔️";
        }

        let small_image = match specialization {
            _ if show_commander => "commander_tag".into(),
            _ if race == JADE_BOT => "jade_bot".into(),
            Some(JADE_BOT) => "jade_bot".into(),
            Some(name) => format!("prof_{}", image_name(name)),
            None => LOGO_ICON.into(),
        };

        let mut large_text = scene.image_text.clone();
        if let Some(region) = account.region {
            large_text += &format!(" [{region}]");
        }

        let small_text = format!(
            "{} {}{guild_tag}",
            text.get(race),
            text.get(specialization.unwrap_or_default())
        );

        let button = scene
            .closest_point_of_interest
            .as_ref()
            .filter(|_| settings.show_point_of_interest_button)
            .map(|poi| Button {
                label: format!("{} PoI: {}", text.get("Closest"), poi.chat_link),
                url: copy_paste_link(poi, &game.character_name),
            });

        Self {
            details,
            state: scene.state.clone(),
            large_image: scene.image.clone(),
            large_text,
            small_image,
            small_text: small_text.trim().into(),
            started_at: Some(started_at),
            // Without others in it, or with a size that cannot be right, there is nothing to show.
            group: game.group.filter(|group| {
                settings.show_group_size && (2..=group.capacity()).contains(&group.size)
            }),
            button,
        }
    }

    /// `client_name` is shown with the logo.
    pub fn not_in_game(client_name: &str, text: &Localizer) -> Self {
        Self {
            state: format!(
                "{} / {}",
                text.get("in character selection"),
                text.get("loading screen")
            ),
            large_image: DEFAULT_IMAGE.into(),
            large_text: text.get("Character Selection").into(),
            small_image: LOGO_ICON.into(),
            small_text: client_name.into(),
            ..Self::default()
        }
    }
}

/// How image names spell the name of a profession or elite specialization.
pub fn image_name(specialization: &str) -> String {
    specialization.replace(' ', "").to_lowercase()
}

/// Links to the page that lets others copy a chat code.
pub fn copy_paste_link(poi: &PointOfInterest, character_name: &str) -> String {
    format!(
        "https://gw2rpc.info/copy-paste?chat_code={}&name={}&character={}",
        url_encode(&poi.chat_link),
        url_encode(&poi.name),
        url_encode(character_name)
    )
}

pub fn url_encode(text: &str) -> String {
    text.bytes().fold(String::new(), |mut result, byte| {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                result.push(byte.into());
            }
            _ => result += &format!("%{byte:02X}"),
        }
        result
    })
}

/// Tracks since when the player has been on a map or in an encounter.
#[derive(Debug, Default)]
pub struct ActivityTimer {
    visit: Option<(String, i32, SystemTime)>,
    encounter: Option<(String, SystemTime)>,
}

impl ActivityTimer {
    pub fn start(
        &mut self,
        character: &str,
        map_id: i32,
        encounter_id: Option<&str>,
        now: SystemTime,
    ) -> SystemTime {
        let visit_start = match &self.visit {
            Some((name, map, start)) if name == character && *map == map_id => *start,
            _ => {
                self.visit = Some((character.into(), map_id, now));
                self.encounter = None;
                now
            }
        };

        let Some(id) = encounter_id else {
            self.encounter = None;
            return visit_start;
        };

        match &self.encounter {
            Some((current, start)) if current == id => *start,
            _ => {
                self.encounter = Some((id.into(), now));
                now
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::{GroupKind, Position},
        localization::Language,
        test_data::{at_continent, at_inches, player, queensdale, spirit_vale},
    };
    use std::time::Duration;

    fn describe(game: &GameSnapshot, map: &MapDetails, settings: &Settings) -> Scene {
        let text = Localizer::new(settings.language);
        Scene::describe(game, map, &Registry::bundled(), settings, &text)
    }

    fn compose(game: &GameSnapshot, settings: &Settings) -> Presence {
        let account = AccountDetails {
            guild_tag: Some("SER".into()),
            region: Some("EU"),
        };

        Presence::in_game(
            game,
            &describe(game, &queensdale(), settings),
            &account,
            SystemTime::UNIX_EPOCH,
            &Registry::bundled(),
            settings,
            &Localizer::new(settings.language),
        )
    }

    fn at(map_id: i32, position: Position) -> GameSnapshot {
        GameSnapshot {
            map_id,
            position,
            ..player()
        }
    }

    #[test]
    fn open_world_shows_closest_point_of_interest() {
        let map = queensdale();
        let game = at(15, at_continent(&map, 43100.0, 28200.0, 0.0));
        let scene = describe(&game, &map, &Settings::default());

        assert_eq!(scene.state, "in Queensdale");
        assert_eq!(scene.image, "15");
        assert_eq!(scene.image_text, "Queensdale near Claypool");
        assert_eq!(
            scene.closest_point_of_interest.unwrap().chat_link,
            "[&BPgAAAA=]"
        );
    }

    #[test]
    fn point_of_interest_can_be_hidden() {
        let hidden = Settings {
            show_point_of_interest: false,
            ..Settings::default()
        };
        let scene = describe(&player(), &queensdale(), &hidden);

        assert_eq!(scene.closest_point_of_interest, None);
        assert_eq!(scene.image_text, "Queensdale");

        let hidden_in_wvw = Settings {
            show_point_of_interest_in_wvw: false,
            ..Settings::default()
        };
        let wvw = MapDetails {
            region_id: Some(7),
            ..queensdale()
        };
        let poi = |map| describe(&player(), map, &hidden_in_wvw).closest_point_of_interest;

        assert_eq!(poi(&wvw), None);
        assert!(poi(&queensdale()).is_some());
    }

    #[test]
    fn mount_is_shown_unless_hidden() {
        let game = GameSnapshot {
            mount_id: 5,
            ..player()
        };
        let hidden = Settings {
            show_mount: false,
            ..Settings::default()
        };

        let shown = describe(&game, &queensdale(), &Settings::default());
        assert_eq!(shown.state, "on raptor in Queensdale");
        assert_eq!(
            describe(&game, &queensdale(), &hidden).state,
            "in Queensdale"
        );
    }

    #[test]
    fn raid_encounter_is_found() {
        let map = spirit_vale();

        for (x, y, height, state, image) in [
            (
                36664.0,
                29917.0,
                0.0,
                "fighting Vale Guardian",
                "vale_guardian",
            ),
            (36932.0, 29245.0, 0.0, "fighting Gorseval", "gorseval"),
            (
                36545.0,
                29257.0,
                90.0,
                "completing Spirit Woods",
                "spirit_woods",
            ),
        ] {
            let game = at(1062, at_continent(&map, x, y, height));
            let scene = describe(&game, &map, &Settings::default());

            assert_eq!(scene.state, state);
            assert_eq!(scene.image, image);
            assert_eq!(scene.encounter_id.as_deref(), Some(image));
        }
    }

    #[test]
    fn raid_without_encounter_shows_the_map() {
        let map = spirit_vale();

        // Above the height limit of the event, and far from everything.
        for (x, y, height) in [(36400.0, 29150.0, 100.0), (36230.0, 27400.0, 0.0)] {
            let game = at(1062, at_continent(&map, x, y, height));
            let scene = describe(&game, &map, &Settings::default());

            assert_eq!(scene.state, "in Spirit Vale");
            assert_eq!(scene.encounter_id, None);
        }
    }

    #[test]
    fn fractal_boss_is_found() {
        for (map_id, x, y, height, state, image) in [
            (
                948,
                -3447.0,
                -4795.0,
                0.0,
                "fighting Elemental Source in Snowblind",
                "elemental_source",
            ),
            (
                947,
                -30047.0,
                -27511.0,
                830.0,
                "fighting Old Tom in Uncategorized",
                "old_tom",
            ),
            (
                947,
                -30047.0,
                -27511.0,
                855.0,
                "fighting Raving Asura in Uncategorized",
                "raving_asura",
            ),
            (
                947,
                -30047.0,
                -27511.0,
                700.0,
                "in fractal: Uncategorized",
                "fotm",
            ),
            (
                872,
                0.0,
                0.0,
                0.0,
                "in fractal: Mistlock Observatory",
                "fotm",
            ),
        ] {
            let map = MapDetails {
                region_id: Some(26),
                ..MapDetails::unknown(map_id)
            };
            let game = at(map_id, at_inches(x, y, height));
            let scene = describe(&game, &map, &Settings::default());

            assert_eq!(scene.state, state);
            assert_eq!(scene.image, image);
            assert_eq!(scene.image_text, "Fractals of the Mists");
        }
    }

    #[test]
    fn unknown_maps_do_not_fail() {
        let state = |map: &MapDetails| describe(&player(), map, &Settings::default()).state;
        let unlisted_fractal = MapDetails {
            region_id: Some(26),
            ..MapDetails::unknown(99999)
        };

        assert_eq!(state(&unlisted_fractal), "in Fractals of the Mists");
        assert_eq!(state(&MapDetails::unknown(1062)), "in Tyria");
        assert_eq!(state(&MapDetails::unknown(15)), "in Tyria");
    }

    #[test]
    fn texts_are_translated() {
        let map = spirit_vale();
        let game = at(1062, at_continent(&map, 36664.0, 29917.0, 0.0));
        let german = Settings {
            language: Language::German,
            ..Settings::default()
        };

        assert_eq!(describe(&game, &map, &german).state, "bekämpft Talwächter");
    }

    #[test]
    fn shows_character() {
        let presence = compose(&player(), &Settings::default());

        assert_eq!(presence.details, "Logan Thackeray [SER]");
        assert_eq!(presence.small_image, "prof_dragonhunter");
        assert_eq!(presence.small_text, "Human Dragonhunter [SER]");
        assert!(presence.large_text.ends_with(" [EU]"));
    }

    #[test]
    fn small_image_follows_the_build() {
        let image = |race_id, profession_id, specialization_id| {
            let game = GameSnapshot {
                race_id,
                profession_id,
                specialization_id,
                ..player()
            };
            compose(&game, &Settings::default()).small_image
        };

        assert_eq!(image(2, 1, 0), "prof_guardian");
        assert_eq!(image(5, 10, 0), "jade_bot");
        assert_eq!(image(2, 99, 999), "gw2rpclogo");
    }

    #[test]
    fn commander_in_combat() {
        let game = GameSnapshot {
            is_commander: true,
            is_in_combat: true,
            ..player()
        };
        let presence = compose(&game, &Settings::default());

        assert_eq!(presence.details, "Commander: Logan Thackeray [SER] ⚔️");
        assert_eq!(presence.small_image, "commander_tag");
    }

    #[test]
    fn guild_and_commander_tag_can_be_hidden() {
        let game = GameSnapshot {
            is_commander: true,
            ..player()
        };
        let settings = Settings {
            show_guild_tag: false,
            show_commander_tag: false,
            ..Settings::default()
        };
        let presence = compose(&game, &settings);

        assert_eq!(presence.details, "Logan Thackeray");
        assert_eq!(presence.small_image, "prof_dragonhunter");
        assert_eq!(presence.small_text, "Human Dragonhunter");
    }

    #[test]
    fn group_is_shown_unless_hidden() {
        let shown = |kind, size, settings: &Settings| {
            let game = GameSnapshot {
                group: Some(Group { kind, size }),
                ..player()
            };
            compose(&game, settings).group.is_some()
        };
        let settings = Settings::default();

        assert!(shown(GroupKind::Party, 2, &settings));
        assert!(shown(GroupKind::RaidSquad, 10, &settings));
        assert!(!shown(GroupKind::Squad, 0, &settings));
        assert!(!shown(GroupKind::Squad, 1, &settings));
        assert!(!shown(GroupKind::Party, 6, &settings));
        assert_eq!(compose(&player(), &settings).group, None);

        let hidden = Settings {
            show_group_size: false,
            ..settings
        };
        assert!(!shown(GroupKind::Party, 2, &hidden));
    }

    #[test]
    fn button_links_to_the_chat_code() {
        let button = compose(&player(), &Settings::default()).button.unwrap();
        assert!(button.label.contains("[&B"));
        assert!(button.url.contains("chat_code=%5B%26BP"));
        assert!(button.url.ends_with("&character=Logan%20Thackeray"));

        let hidden = Settings {
            show_point_of_interest_button: false,
            ..Settings::default()
        };
        let presence = compose(&player(), &hidden);
        assert_eq!(presence.button, None);
        assert!(presence.large_text.contains(" near "));
    }

    #[test]
    fn timer_follows_map_and_encounter() {
        let mut timer = ActivityTimer::default();
        let at = |minute: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(minute * 60);

        assert_eq!(timer.start("A", 1, None, at(0)), at(0));
        assert_eq!(timer.start("A", 1, None, at(1)), at(0));
        assert_eq!(timer.start("A", 1, Some("boss"), at(2)), at(2));
        assert_eq!(timer.start("A", 1, Some("boss"), at(3)), at(2));
        assert_eq!(timer.start("A", 1, None, at(4)), at(0));
        assert_eq!(timer.start("A", 1, Some("boss"), at(5)), at(5)); // a new attempt
        assert_eq!(timer.start("A", 2, None, at(6)), at(6));
        assert_eq!(timer.start("B", 2, None, at(7)), at(7));
    }
}
