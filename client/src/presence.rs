//! Decides which texts and images are shown on Discord.

use crate::config::Config;
use crate::game::{Map, Poi, Snapshot};
use crate::locale::Translator;
use crate::registry::Registry;

const FRACTALS: &str = "Fractals of the Mists";
const JADE_BOT: &str = "Jade Bot";
const LOGO: &str = "gw2rpclogo";

/// Everything shown on Discord. Times are in seconds since 1970.
#[derive(Clone, Debug, PartialEq)]
pub struct Presence {
    pub details: String,
    pub state: String,
    pub large_image: String,
    pub large_text: String,
    pub small_image: String,
    pub small_text: String,
    pub started_at: Option<u64>,
    pub button: Option<Button>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub label: String,
    pub url: String,
}

/// Details that need an API key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub guild_tag: Option<String>,
    pub region: Option<&'static str>,
}

/// Where the player is and what they are doing there.
#[derive(Debug, PartialEq)]
pub struct Scene {
    pub state: String,
    image: String,
    image_text: String,
    /// Identifies the current boss or event, if there is one.
    pub encounter: Option<String>,
    pub poi: Option<Poi>,
}

impl Scene {
    pub fn describe(game: &Snapshot, map: &Map, registry: &Registry, config: &Config, text: &Translator) -> Self {
        let t = |id| text.get(id);

        if let Some(fractal) = registry.fractal(map.id) {
            let name = t(&fractal.name);
            return match fractal.boss(game.position) {
                Some(boss) => Self {
                    state: format!("{}{} {}{name}", t("fighting "), t(&boss.name), t("in ")),
                    image: boss.image(),
                    image_text: t(FRACTALS).to_owned(),
                    encounter: Some(boss.name.clone()),
                    poi: None,
                },
                None => Self::fractals(format!("{}{}: {name}", t("in "), t("fractal")), text),
            };
        }
        if map.is_fractal() {
            return Self::fractals(format!("{}{}", t("in "), t(FRACTALS)), text);
        }

        if registry.is_raid(map.id) {
            let here = map.to_continent(game.position);
            if let Some(encounter) = here.and_then(|here| registry.encounter(map.id, here, game.position.height)) {
                let id = encounter.readable_name();
                let name = t(&id);
                return Self {
                    state: format!("{}{name}", t(if encounter.is_boss() { "fighting " } else { "completing " })),
                    image: encounter.id.clone(),
                    image_text: format!("{name} - {}", map.name),
                    encounter: Some(encounter.id.clone()),
                    poi: None,
                };
            }
        }

        let mut state = format!("{}{}", t("in "), map.name);
        if let Some(mount) = registry.mount(game.mount).filter(|_| config.show_mount) {
            state = format!("{} {} {state}", t("on"), t(mount));
        }

        let shows_poi = config.show_poi && (config.show_poi_in_wvw || !map.is_wvw()) && !registry.is_raid(map.id);
        let poi = map.closest_poi(game.position).filter(|_| shows_poi).cloned();
        let near = poi.as_ref().map(|poi| format!("{}{}", t(" near "), poi.name)).unwrap_or_default();

        Self {
            state,
            image: registry.map_image(map.id, map.region),
            image_text: format!("{}{near}", map.name),
            encounter: None,
            poi,
        }
    }

    fn fractals(state: String, text: &Translator) -> Self {
        Self { state, image: "fotm".into(), image_text: text.get(FRACTALS).into(), encounter: None, poi: None }
    }
}

impl Presence {
    pub fn in_game(
        game: &Snapshot,
        scene: &Scene,
        account: &Account,
        started_at: u64,
        registry: &Registry,
        config: &Config,
        text: &Translator,
    ) -> Self {
        let race = registry.race(game.race).unwrap_or_default();
        let specialization = registry.specialization(game.specialization, game.profession);
        let guild_tag = account.guild_tag.as_ref().filter(|_| config.show_guild_tag);
        let guild_tag = guild_tag.map(|tag| format!(" [{tag}]")).unwrap_or_default();
        let shows_commander = config.show_commander_tag && game.is_commander;

        let mut details = format!("{}{guild_tag}", game.character);
        if shows_commander {
            details = format!("{}: {details}", text.get("Commander"));
        }
        if game.is_in_combat {
            details += " ⚔️";
        }

        let small_image = if shows_commander {
            "commander_tag".to_owned()
        } else if race == JADE_BOT || specialization == Some(JADE_BOT) {
            "jade_bot".to_owned()
        } else {
            specialization.map_or_else(|| LOGO.to_owned(), specialization_image)
        };

        Self {
            details,
            state: scene.state.clone(),
            large_image: scene.image.clone(),
            large_text: scene.image_text.clone() + &account.region.map(|name| format!(" [{name}]")).unwrap_or_default(),
            small_image,
            small_text: format!("{} {}{guild_tag}", text.get(race), text.get(specialization.unwrap_or_default()))
                .trim()
                .to_owned(),
            started_at: Some(started_at),
            button: scene.poi.as_ref().filter(|_| config.show_poi_button).map(|poi| Button {
                label: format!("{} PoI: {}", text.get("Closest"), poi.chat_link),
                url: copy_paste_link(poi, &game.character),
            }),
        }
    }

    pub fn not_in_game(text: &Translator) -> Self {
        Self {
            details: String::new(),
            state: format!("{} / {}", text.get("in character selection"), text.get("loading screen")),
            large_image: "default".into(),
            large_text: text.get("Character Selection").into(),
            small_image: LOGO.into(),
            small_text: concat!("GW2RPC ", env!("CARGO_PKG_VERSION")).into(),
            started_at: None,
            button: None,
        }
    }
}

/// The name of the image on Discord and, with ".png", on the website.
pub fn specialization_image(name: &str) -> String {
    format!("prof_{}", name.replace(' ', "").to_lowercase())
}

/// Links to the page that lets others copy a chat code.
pub fn copy_paste_link(poi: &Poi, character: &str) -> String {
    let [code, name, character] = [&poi.chat_link, &poi.name, character].map(percent_encode);
    format!("https://gw2rpc.info/copy-paste?chat_code={code}&name={name}&character={character}")
}

pub fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Tracks since when the player has been on a map or in an encounter.
#[derive(Default)]
pub struct Timer {
    visit: Option<(String, u32)>,
    encounter: Option<String>,
    visit_start: u64,
    encounter_start: u64,
}

impl Timer {
    pub fn start_of(&mut self, game: &Snapshot, encounter: Option<&str>, now: u64) -> u64 {
        if !self.visit.as_ref().is_some_and(|(character, map)| *character == game.character && *map == game.map) {
            self.visit = Some((game.character.clone(), game.map));
            self.visit_start = now;
            self.encounter = None;
        }
        if self.encounter.as_deref() != encounter {
            self.encounter = encounter.map(str::to_owned);
            self.encounter_start = now;
        }
        if encounter.is_some() { self.encounter_start } else { self.visit_start }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Position;
    use crate::game::tests::{at_continent, at_inches, player, queensdale, spirit_vale};

    fn describe(game: &Snapshot, map: &Map, change: fn(&mut Config)) -> Scene {
        describe_in("en", game, map, change)
    }

    fn describe_in(language: &str, game: &Snapshot, map: &Map, change: fn(&mut Config)) -> Scene {
        let mut config = Config::parse("");
        change(&mut config);
        Scene::describe(game, map, &Registry::bundled(), &config, &Translator::new(language))
    }

    fn compose(game: &Snapshot, change: fn(&mut Config)) -> Presence {
        let mut config = Config::parse("");
        change(&mut config);
        let (registry, text) = (Registry::bundled(), Translator::new("en"));
        let scene = Scene::describe(game, &queensdale(), &registry, &config, &text);
        let account = Account { guild_tag: Some("SER".into()), region: Some("EU") };
        Presence::in_game(game, &scene, &account, 100, &registry, &config, &text)
    }

    #[test]
    fn open_world() {
        let map = queensdale();
        let mut game = player(15, at_continent(&map, 43100.0, 28200.0, 0.0));
        let scene = describe(&game, &map, |_| {});
        assert_eq!((scene.state.as_str(), scene.image.as_str()), ("in Queensdale", "15"));
        assert_eq!(scene.image_text, "Queensdale near Claypool");

        game.mount = 5;
        assert_eq!(describe(&game, &map, |_| {}).state, "on raptor in Queensdale");
        assert_eq!(describe(&game, &map, |config| config.show_mount = false).state, "in Queensdale");
        assert_eq!(describe(&game, &map, |config| config.show_poi = false).poi, None);

        let wvw = Map { region: Some(7), ..map.clone() };
        assert!(describe(&game, &wvw, |_| {}).poi.is_some());
        assert_eq!(describe(&game, &wvw, |config| config.show_poi_in_wvw = false).poi, None);
        assert!(describe(&game, &map, |config| config.show_poi_in_wvw = false).poi.is_some());
    }

    #[test]
    fn raids() {
        let map = spirit_vale();
        for (x, y, height, state, encounter) in [
            (36664.0, 29917.0, 0.0, "fighting Vale Guardian", Some("vale_guardian")),
            (36932.0, 29245.0, 0.0, "fighting Gorseval", Some("gorseval")),
            (36545.0, 29257.0, 90.0, "completing Spirit Woods", Some("spirit_woods")),
            (36400.0, 29150.0, 100.0, "in Spirit Vale", None),
            (36230.0, 27400.0, 0.0, "in Spirit Vale", None),
        ] {
            let scene = describe(&player(1062, at_continent(&map, x, y, height)), &map, |_| {});
            assert_eq!((scene.state.as_str(), scene.encounter.as_deref()), (state, encounter));
        }
        let game = player(1062, at_continent(&map, 36664.0, 29917.0, 0.0));
        assert_eq!(describe_in("de", &game, &map, |_| {}).state, "bekämpft Talwächter");
    }

    #[test]
    fn fractals() {
        for (id, x, y, height, state, image) in [
            (948, -3447.0, -4795.0, 0.0, "fighting Elemental Source in Snowblind", "elemental_source"),
            (947, -30047.0, -27511.0, 830.0, "fighting Old Tom in Uncategorized", "old_tom"),
            (947, -30047.0, -27511.0, 855.0, "fighting Raving Asura in Uncategorized", "raving_asura"),
            (947, -30047.0, -27511.0, 700.0, "in fractal: Uncategorized", "fotm"),
            (872, 0.0, 0.0, 0.0, "in fractal: Mistlock Observatory", "fotm"),
            (99999, 0.0, 0.0, 0.0, "in Fractals of the Mists", "fotm"),
        ] {
            let map = Map { region: Some(26), ..Map::unknown(id) };
            let scene = describe(&player(id, at_inches(x, y, height)), &map, |_| {});
            assert_eq!((scene.state.as_str(), scene.image.as_str()), (state, image));
        }
    }

    #[test]
    fn unknown_maps() {
        for id in [15, 1062] {
            let scene = describe(&player(id, Position::default()), &Map::unknown(id), |_| {});
            assert_eq!(scene.state, "in Tyria");
        }
    }

    #[test]
    fn character() {
        let mut game = player(15, Position::default());
        let presence = compose(&game, |_| {});
        assert_eq!(presence.details, "Logan Thackeray [SER]");
        assert_eq!(presence.small_image, "prof_dragonhunter");
        assert_eq!(presence.small_text, "Human Dragonhunter [SER]");
        assert!(presence.large_text.ends_with(" [EU]"));
        let button = presence.button.unwrap();
        assert!(button.label.starts_with("Closest PoI: [&BP"));
        assert!(button.url.contains("chat_code=%5B%26BP") && button.url.ends_with("&character=Logan%20Thackeray"));

        game.is_commander = true;
        game.is_in_combat = true;
        let presence = compose(&game, |config| config.show_poi_button = false);
        assert_eq!(presence.details, "Commander: Logan Thackeray [SER] ⚔️");
        assert_eq!((presence.small_image.as_str(), presence.button), ("commander_tag", None));

        let hide = |config: &mut Config| (config.show_guild_tag, config.show_commander_tag) = (false, false);
        let presence = compose(&game, hide);
        assert_eq!(
            (presence.details.as_str(), presence.small_image.as_str()),
            ("Logan Thackeray ⚔️", "prof_dragonhunter")
        );

        let bot = Snapshot { race: 5, profession: 10, specialization: 0, is_commander: false, ..game.clone() };
        assert_eq!(compose(&bot, |_| {}).small_image, "jade_bot");
        let unknown = Snapshot { profession: 99, specialization: 999, is_commander: false, ..game };
        assert_eq!(compose(&unknown, |_| {}).small_image, "gw2rpclogo");
    }

    #[test]
    fn timer_follows_map_and_encounter() {
        let mut timer = Timer::default();
        let on = |character: &str, map| Snapshot { character: character.into(), ..player(map, Position::default()) };
        assert_eq!(timer.start_of(&on("A", 1), None, 0), 0);
        assert_eq!(timer.start_of(&on("A", 1), Some("boss"), 2), 2);
        assert_eq!(timer.start_of(&on("A", 1), Some("boss"), 3), 2);
        assert_eq!(timer.start_of(&on("A", 1), None, 4), 0);
        assert_eq!(timer.start_of(&on("A", 1), Some("boss"), 5), 5, "a new attempt");
        assert_eq!(timer.start_of(&on("A", 2), None, 6), 6);
        assert_eq!(timer.start_of(&on("B", 2), None, 7), 7);
    }
}
