//! The user's settings, stored as JSON in the addon's folder.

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
    pub announce_raids: bool,
    pub announce_in_wvw: bool,
    /// Discord webhook URLs, separated by commas.
    pub webhooks: String,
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

    /// The API key, if it could be sent at all.
    pub fn api_key(&self) -> Option<&str> {
        let key = self.api_key.trim();
        let is_plausible = key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        (!key.is_empty() && is_plausible).then_some(key)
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
        let key = |api_key: &str| {
            let settings = Settings {
                api_key: api_key.into(),
                ..Settings::default()
            };
            settings.api_key().map(str::to_owned)
        };

        assert_eq!(key(""), None);
        assert_eq!(key("not a\nkey"), None);
        assert_eq!(key(" 1234-ABCD "), Some("1234-ABCD".into()));
    }
}
