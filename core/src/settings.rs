//! What the user wants to share.

use crate::localization::Language;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};
use ureq::http::Uri;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub show_status: bool,
    pub language: Language,
    pub show_guild_tag: bool,
    pub show_commander_tag: bool,
    pub show_mount: bool,
    pub show_group_size: bool,
    pub show_point_of_interest: bool,
    pub show_point_of_interest_in_wvw: bool,
    pub show_point_of_interest_button: bool,
    /// On the live map. Must stay off unless the user turns it on.
    pub share_position: bool,
    /// Also show the name of the character there. Must stay off unless the user turns it on.
    pub share_name: bool,
    pub announce_raids: bool,
    pub announce_in_wvw: bool,
    /// Discord webhook URLs, separated by commas.
    pub webhooks: String,
    /// Guild Wars 2 API keys of one or more accounts, separated by commas.
    pub api_key: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_status: true,
            language: Language::default(),
            show_guild_tag: true,
            show_commander_tag: true,
            show_mount: true,
            show_group_size: true,
            show_point_of_interest: true,
            show_point_of_interest_in_wvw: true,
            show_point_of_interest_button: true,
            share_position: false,
            share_name: false,
            announce_raids: true,
            announce_in_wvw: true,
            webhooks: String::new(),
            api_key: String::new(),
        }
    }
}

impl Settings {
    /// Loads the settings, or the defaults if there are none yet.
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(json) => Ok(serde_json::from_str(&json)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }

        // Written to a second file first, so that a crash cannot leave a damaged one behind.
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_string_pretty(self)?)?;
        fs::rename(temporary, path)
    }

    /// Saves what was changed compared to `before`, and returns the result. Another game may have
    /// changed the file in the meantime. Its changes are kept, so that nothing is turned on again
    /// that was turned off there.
    pub fn save_changes(&self, before: &Self, path: &Path) -> io::Result<Self> {
        let mut result = match Self::load(path) {
            Ok(saved) if path.exists() => serde_json::to_value(saved)?,
            _ => serde_json::to_value(before)?,
        };
        let (before, after) = (serde_json::to_value(before)?, serde_json::to_value(self)?);

        for (name, value) in after.as_object().into_iter().flatten() {
            if before[name] != *value {
                result[name] = value.clone();
            }
        }

        let result: Self = serde_json::from_value(result)?;
        result.save(path)?;
        Ok(result)
    }

    /// The API keys, without those that could not be sent at all.
    pub fn api_keys(&self) -> Vec<&str> {
        let is_plausible = |key: &&str| key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');

        self.api_key
            .split(',')
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .filter(is_plausible)
            .collect()
    }

    /// The valid webhook URLs, without duplicates.
    pub fn webhook_urls(&self) -> Vec<&str> {
        let mut urls = Vec::new();

        for url in self.webhooks.split(',').map(str::trim) {
            let is_https = url
                .parse::<Uri>()
                .is_ok_and(|uri| uri.scheme_str() == Some("https") && uri.host().is_some());

            if is_https && !urls.contains(&url) {
                urls.push(url);
            }
        }

        urls
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn survives_a_round_trip() {
        let folder = env::temp_dir().join(format!("gw2rpc-settings-{}", std::process::id()));
        let path = folder.join("nested").join("settings.json");

        assert_eq!(Settings::load(&path).unwrap(), Settings::default());

        let settings = Settings {
            language: Language::French,
            show_mount: false,
            api_key: "ABC".into(),
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        settings.save(&path).unwrap(); // replaces the file
        assert_eq!(Settings::load(&path).unwrap(), settings);

        fs::write(&path, "{ damaged").unwrap();
        assert!(Settings::load(&path).is_err());

        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn changes_of_another_game_are_kept() {
        let path = env::temp_dir().join(format!("gw2rpc-merge-{}.json", std::process::id()));
        let sharing = Settings {
            share_position: true,
            ..Settings::default()
        };
        sharing.save(&path).unwrap();

        // Two games have loaded the same settings. The first one stops sharing.
        let mut first = sharing.clone();
        first.share_position = false;
        first.save_changes(&sharing, &path).unwrap();

        // The second one still has the old state and changes something else.
        let mut second = sharing.clone();
        second.show_mount = false;
        let result = second.save_changes(&sharing, &path).unwrap();

        assert!(!result.share_position && !result.show_mount);
        assert_eq!(Settings::load(&path).unwrap(), result);
        fs::remove_file(&path).unwrap();

        // Without a file, all settings are kept.
        let result = second.save_changes(&sharing, &path).unwrap();
        assert_eq!(result, second);
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn missing_settings_get_their_default() {
        let settings: Settings = serde_json::from_str(r#"{"language":"german","old":1}"#).unwrap();

        assert_eq!(settings.language, Language::German);
        assert!(settings.show_mount);
    }

    #[test]
    fn only_valid_https_urls_are_used() {
        for (webhooks, count) in [
            ("", 0),
            ("nonsense, http://example.test/a, file:///c:/x", 0),
            (
                " https://example.test/a ,,https://example.test/b,https://example.test/a",
                2,
            ),
        ] {
            let settings = Settings {
                webhooks: webhooks.into(),
                ..Settings::default()
            };
            assert_eq!(settings.webhook_urls().len(), count, "{webhooks}");
        }
    }

    #[test]
    fn implausible_api_keys_are_ignored() {
        let settings = Settings {
            api_key: " 1234-ABCD ,, not a\nkey,5678-EF".into(),
            ..Settings::default()
        };

        assert_eq!(settings.api_keys(), ["1234-ABCD", "5678-EF"]);
        assert!(Settings::default().api_keys().is_empty());
    }

    #[test]
    fn the_position_is_only_shared_if_turned_on() {
        let from_older_version: Settings = serde_json::from_str("{}").unwrap();

        for settings in [Settings::default(), from_older_version] {
            assert!(!settings.share_position && !settings.share_name);
        }
    }
}
