//! Posts to Discord webhooks once each time the player tags up.

use crate::{
    game::{GameSnapshot, MapDetails},
    http::Http,
    localization::Localizer,
    presence::{Scene, copy_paste_link, image_name},
    registry::Registry,
    settings::Settings,
};
use serde_json::{Value, json};

const WEBSITE: &str = "https://gw2rpc.info";
const IMAGES: &str = "https://gw2rpc.info/static/img";
const EMBED_COLOR: u32 = 12660011;

#[derive(Default)]
pub struct RaidAnnouncer {
    has_announced: bool,
}

impl RaidAnnouncer {
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        http: &dyn Http,
        game: &GameSnapshot,
        map: &MapDetails,
        scene: &Scene,
        registry: &Registry,
        settings: &Settings,
        text: &Localizer,
    ) {
        if !game.is_commander {
            self.has_announced = false;
            return;
        }

        // Without the map's details, this could be WvW. They are loaded again later.
        if !map.is_known() {
            return;
        }

        if self.has_announced
            || !settings.announce_raids
            || (map.is_wvw() && !settings.announce_in_wvw)
        {
            return;
        }

        let webhooks = settings.webhook_urls();
        if webhooks.is_empty() {
            return;
        }

        self.has_announced = true;
        let body = payload(game, scene, registry, text).to_string();

        for (index, url) in webhooks.into_iter().enumerate() {
            if let Err(e) = http.post_json(url, &body) {
                // The URL is a secret, so only its position is logged.
                log::warn!("Could not announce the raid to webhook {}: {e}", index + 1);
            }
        }
    }
}

fn payload(game: &GameSnapshot, scene: &Scene, registry: &Registry, text: &Localizer) -> Value {
    let logo = format!("{IMAGES}/logo.png");

    let icon = registry
        .specialization(game.specialization_id, game.profession_id)
        .map(|name| format!("{IMAGES}/professions/prof_{}.png", image_name(name)));

    let mut fields = vec![json!({
        "name": text.get("Copy and paste the following to join"),
        "value": format!("`/sqjoin {}`", game.character_name)
    })];
    let mut url = WEBSITE.to_owned();

    if let Some(poi) = &scene.closest_point_of_interest {
        fields.push(json!({
            "name": text.get("Closest PoI"),
            "value": format!("*{}: `{}`*", poi.name, poi.chat_link)
        }));
        url = copy_paste_link(poi, &game.character_name);
    }

    json!({
        "username": "GW2RPC",
        "avatar_url": logo,
        "embeds": [{
            "author": {
                "name": text.get("GW2RPC Raid Announcer"),
                "icon_url": icon.as_ref().unwrap_or(&logo),
                "url": WEBSITE
            },
            "thumbnail": { "url": format!("{IMAGES}/professions/commander_tag.png") },
            "footer": { "text": format!("by GW2RPC {WEBSITE}"), "icon_url": logo },
            "title": format!("{} {} {}", game.character_name, text.get("tagged up"), scene.state),
            "url": url,
            "color": EMBED_COLOR,
            "timestamp": jiff::Timestamp::now().to_string(),
            "fields": fields
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        http::HttpError,
        test_data::{FakeHttp, player, queensdale},
    };

    struct Setup {
        http: FakeHttp,
        announcer: RaidAnnouncer,
        settings: Settings,
        map: MapDetails,
    }

    impl Setup {
        fn new() -> Self {
            Self {
                http: FakeHttp::default(),
                announcer: RaidAnnouncer::default(),
                settings: Settings {
                    webhooks: "https://example.test/a, https://example.test/b".into(),
                    ..Settings::default()
                },
                map: queensdale(),
            }
        }

        /// Returns how many posts there have been so far.
        fn update(&mut self, is_commander: bool) -> usize {
            let game = GameSnapshot {
                is_commander,
                ..player()
            };
            let registry = Registry::bundled();
            let text = Localizer::new(self.settings.language);
            let scene = Scene::describe(&game, &self.map, &registry, &self.settings, &text);

            self.announcer.update(
                &self.http,
                &game,
                &self.map,
                &scene,
                &registry,
                &self.settings,
                &text,
            );
            self.http.posts.borrow().len()
        }
    }

    #[test]
    fn announces_once_per_tag_up() {
        let mut setup = Setup::new();

        assert_eq!(setup.update(false), 0);
        assert_eq!(setup.update(true), 2); // one per webhook
        assert_eq!(setup.update(true), 2);
        assert_eq!(setup.update(false), 2);
        assert_eq!(setup.update(true), 4);

        let (url, body) = setup.http.posts.borrow()[0].clone();
        assert_eq!(url, "https://example.test/a");

        let body: Value = serde_json::from_str(&body).unwrap();
        let embed = &body["embeds"][0];
        assert_eq!(embed["title"], "Logan Thackeray tagged up in Queensdale");
        assert_eq!(embed["fields"][0]["value"], "`/sqjoin Logan Thackeray`");
        assert!(embed["timestamp"].as_str().unwrap().ends_with('Z'));
        assert!(
            embed["fields"][1]["value"]
                .as_str()
                .unwrap()
                .contains("[&BP")
        );
    }

    #[test]
    fn respects_the_settings() {
        let mut setup = Setup::new();

        setup.settings.announce_raids = false;
        assert_eq!(setup.update(true), 0);

        setup.settings.announce_raids = true;
        let webhooks = std::mem::take(&mut setup.settings.webhooks);
        assert_eq!(setup.update(true), 0);

        setup.settings.webhooks = webhooks;
        setup.settings.announce_in_wvw = false;
        setup.map.region_id = Some(7);
        assert_eq!(setup.update(true), 0);

        setup.settings.announce_in_wvw = true;
        assert_eq!(setup.update(true), 2);
    }

    #[test]
    fn waits_until_the_map_is_known() {
        let mut setup = Setup::new();

        // It could be WvW.
        let map = std::mem::replace(&mut setup.map, MapDetails::unknown(38));
        assert_eq!(setup.update(true), 0);

        setup.map = map;
        assert_eq!(setup.update(true), 2);
    }

    #[test]
    fn failing_webhook_does_not_stop_the_others() {
        let mut setup = Setup::new();
        setup.http.post_error = Some(HttpError::Status(404));

        assert_eq!(setup.update(true), 2);
    }
}
