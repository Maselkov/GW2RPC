//! Posts to Discord webhooks once each time the player tags up.

use crate::config::Config;
use crate::game::{Map, Snapshot};
use crate::http::Http;
use crate::locale::Translator;
use crate::presence::{Scene, copy_paste_link, specialization_image};
use crate::registry::Registry;
use serde_json::{Value, json};
use std::sync::Arc;

const WEBSITE: &str = "https://gw2rpc.info";
const IMAGES: &str = "https://gw2rpc.info/static/img";
const COLOR: u32 = 12_660_011;

pub struct Announcer {
    http: Arc<dyn Http>,
    has_announced: bool,
}

impl Announcer {
    pub fn new(http: Arc<dyn Http>) -> Self {
        Self { http, has_announced: false }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        game: &Snapshot,
        map: &Map,
        scene: &Scene,
        registry: &Registry,
        config: &Config,
        text: &Translator,
        now: u64,
    ) {
        if !game.is_commander {
            self.has_announced = false;
            return;
        }
        let is_wanted = config.announce_raids && (config.announce_in_wvw || !map.is_wvw());
        if self.has_announced || !is_wanted || config.webhooks.is_empty() {
            return;
        }
        self.has_announced = true;

        let message = message(game, scene, registry, text, now);
        for (index, webhook) in config.webhooks.iter().enumerate() {
            if let Err(error) = self.http.post(webhook, &message) {
                // The address is a secret. The error may contain it, so only its status is logged.
                crate::log!("Could not announce the raid to webhook {}: status {:?}", index + 1, error.status);
            }
        }
    }
}

fn message(game: &Snapshot, scene: &Scene, registry: &Registry, text: &Translator, now: u64) -> Value {
    let specialization = registry.specialization(game.specialization, game.profession);
    let icon = specialization.map_or("logo".to_owned(), |name| format!("professions/{}", specialization_image(name)));

    let mut fields = vec![json!({
        "name": text.get("Copy and paste the following to join"),
        "value": format!("`/sqjoin {}`", game.character),
    })];
    if let Some(poi) = &scene.poi {
        fields
            .push(json!({ "name": text.get("Closest PoI"), "value": format!("*{}: `{}`*", poi.name, poi.chat_link) }));
    }

    json!({
        "username": "GW2RPC",
        "avatar_url": format!("{IMAGES}/logo.png"),
        "embeds": [{
            "author": { "name": text.get("GW2RPC Raid Announcer"), "icon_url": format!("{IMAGES}/{icon}.png"), "url": WEBSITE },
            "thumbnail": { "url": format!("{IMAGES}/professions/commander_tag.png") },
            "footer": { "text": format!("by GW2RPC {WEBSITE}"), "icon_url": format!("{IMAGES}/logo.png") },
            "title": format!("{} {} {}", game.character, text.get("tagged up"), scene.state),
            "url": scene.poi.as_ref().map_or(WEBSITE.to_owned(), |poi| copy_paste_link(poi, &game.character)),
            "color": COLOR,
            "timestamp": iso_time(now),
            "fields": fields,
        }],
    })
}

/// Formats seconds since 1970 as UTC, e.g. "2026-12-23T11:05:09Z".
pub fn iso_time(seconds: u64) -> String {
    let (days, time) = (seconds / 86_400, seconds % 86_400);
    // Counts in years from March, so that leap days come last. By Howard Hinnant.
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", time / 3600, time / 60 % 60, time % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Position;
    use crate::game::tests::{player, queensdale};
    use crate::http::tests::FakeHttp;

    fn run(
        http: &Arc<FakeHttp>,
        announcer: &mut Announcer,
        is_commander: bool,
        map: &Map,
        change: fn(&mut Config),
    ) -> usize {
        let mut config = Config::parse("[Webhooks]\nWebHook = https://example.test/a, https://example.test/b");
        change(&mut config);
        let game = Snapshot { is_commander, ..player(15, Position::default()) };
        let (registry, text) = (Registry::bundled(), Translator::new("en"));
        let scene = Scene::describe(&game, map, &registry, &config, &text);
        announcer.update(&game, map, &scene, &registry, &config, &text, 0);
        http.urls().len()
    }

    #[test]
    fn announces_once_per_tag_up() {
        let http = Arc::new(FakeHttp::default());
        http.broken.lock().unwrap().push("/a".into());
        let (mut announcer, map) = (Announcer::new(http.clone()), queensdale());
        for (is_commander, expected) in [(false, 0), (true, 2), (true, 2), (false, 2), (true, 4)] {
            assert_eq!(run(&http, &mut announcer, is_commander, &map, |_| {}), expected);
        }
        let requests = http.requests.lock().unwrap();
        let embed = &requests[0].1["embeds"][0];
        assert_eq!(embed["title"], "Logan Thackeray tagged up in Queensdale");
        assert_eq!(embed["fields"][0]["value"], "`/sqjoin Logan Thackeray`");
        assert!(embed["fields"][1]["value"].as_str().unwrap().contains("[&BP"));
    }

    #[test]
    fn respects_the_options() {
        let http = Arc::new(FakeHttp::default());
        let (mut announcer, wvw) = (Announcer::new(http.clone()), Map { region: Some(7), ..queensdale() });
        assert_eq!(run(&http, &mut announcer, true, &wvw, |config| config.announce_raids = false), 0);
        assert_eq!(run(&http, &mut announcer, true, &wvw, |config| config.webhooks.clear()), 0);
        assert_eq!(run(&http, &mut announcer, true, &wvw, |config| config.announce_in_wvw = false), 0);
        assert_eq!(run(&http, &mut announcer, true, &wvw, |_| {}), 2);
    }

    #[test]
    fn formats_times() {
        assert_eq!(iso_time(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_time(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_time(1_798_023_909), "2026-12-23T11:05:09Z");
    }
}
