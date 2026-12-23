//! Reads and changes `config.ini`. Comments and unknown entries are kept when it is changed.

use gw2rpc_core::{localization::Language, settings::Settings};
use std::path::{Path, PathBuf};

const DEFAULT: &str = include_str!("../../config.ini");

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// What the core needs to know.
    pub settings: Settings,
    pub close_with_game: bool,
    pub debug: bool,
}

/// An option that can be changed in the tray menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Switch {
    AnnounceRaids,
    SharePosition,
    ShareName,
}

impl Switch {
    fn location(self) -> (&'static str, &'static str) {
        match self {
            Switch::AnnounceRaids => ("Webhooks", "AnnounceRaid"),
            Switch::SharePosition => ("LiveMap", "SharePosition"),
            Switch::ShareName => ("LiveMap", "ShareName"),
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Self {
        let get = |section, key| find(text, section, key).unwrap_or_default();
        let is_on = |section, key, default| parse_bool(&get(section, key)).unwrap_or(default);

        Self {
            close_with_game: is_on("Settings", "CloseWithGw2", false),
            debug: get("Settings", "LogLevel").eq_ignore_ascii_case("debug"),
            settings: Settings {
                api_key: get("API", "APIKey"),
                show_guild_tag: is_on("Settings", "DisplayGuildTag", true),
                show_commander_tag: !is_on("Settings", "HideCommanderTag", false),
                show_mount: !is_on("Settings", "HideMounts", false),
                language: Language::from_code(&get("Settings", "Lang")).unwrap_or_default(),
                show_point_of_interest: !is_on("PointsOfInterest", "DisableCompletely", false),
                show_point_of_interest_in_wvw: !is_on("PointsOfInterest", "DisableInWvW", false),
                show_point_of_interest_button: !is_on("PointsOfInterest", "HidePoiButton", false),
                webhooks: get("Webhooks", "WebHook"),
                announce_raids: is_on("Webhooks", "AnnounceRaid", true),
                announce_in_wvw: !is_on("Webhooks", "DisableInWvW", false),
                // Both must stay off unless the player turns them on.
                share_position: is_on("LiveMap", "SharePosition", false),
                share_name: is_on("LiveMap", "ShareName", false),
                ..Settings::default()
            },
        }
    }

    /// The current value of an option.
    pub fn switch(&mut self, switch: Switch) -> &mut bool {
        match switch {
            Switch::AnnounceRaids => &mut self.settings.announce_raids,
            Switch::SharePosition => &mut self.settings.share_position,
            Switch::ShareName => &mut self.settings.share_name,
        }
    }
}

pub struct ConfigFile {
    path: PathBuf,
}

impl ConfigFile {
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_owned(),
        }
    }

    /// Creates the file with the default options if there is none.
    pub fn load(&self) -> Config {
        match std::fs::read(&self.path) {
            Ok(bytes) => Config::parse(&String::from_utf8_lossy(&bytes)),
            Err(_) => {
                if let Err(error) = std::fs::write(&self.path, DEFAULT) {
                    log::warn!("Could not create {}: {error}", self.path.display());
                }
                Config::parse(DEFAULT)
            }
        }
    }

    pub fn set(&self, switch: Switch, value: bool) -> std::io::Result<()> {
        let (section, key) = switch.location();
        let text = String::from_utf8_lossy(&std::fs::read(&self.path)?).into_owned();
        std::fs::write(
            &self.path,
            replace(&text, section, key, if value { "True" } else { "False" }),
        )
    }
}

fn section_of(line: &str) -> Option<&str> {
    // Some editors start the file with an invisible character.
    let line = line.trim_start_matches('\u{feff}').trim();
    line.strip_prefix('[')?.split(']').next()
}

/// Splits an entry into key and value. Keys are not case-sensitive.
fn entry_of(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start_matches('\u{feff}').trim();
    if line.starts_with(['#', ';', '[']) {
        return None;
    }
    let (key, value) = line.split_once(['=', ':'])?;
    Some((key.trim(), split_comment(value).0.trim()))
}

/// Splits off a comment such as "  ; explanation" after a value, as in the readme.
fn split_comment(value: &str) -> (&str, &str) {
    let start = value
        .match_indices(';')
        .map(|(index, _)| index)
        .find(|&index| value[..index].ends_with([' ', '\t']));
    let end = value[..start.unwrap_or(value.len())].trim_end().len();
    value.split_at(end)
}

fn find(text: &str, section: &str, key: &str) -> Option<String> {
    let mut current = "";
    let mut lines = text.lines();

    while let Some(line) = lines.next() {
        if let Some(name) = section_of(line) {
            current = name;
        } else if let Some((name, value)) = entry_of(line)
            && current.eq_ignore_ascii_case(section)
            && name.eq_ignore_ascii_case(key)
        {
            let mut value = value.to_owned();

            // A list can continue on the next lines if they are indented.
            for line in lines.take_while(|line| line.starts_with([' ', '\t'])) {
                if !value.ends_with(',') {
                    break;
                }
                value += split_comment(line).0.trim();
            }
            return Some(value);
        }
    }
    None
}

fn replace(text: &str, section: &str, key: &str, value: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut current = String::new();
    let mut end_of_section = None;

    for (index, line) in lines.iter_mut().enumerate() {
        if let Some(name) = section_of(line) {
            current = name.to_owned();
        }
        if !current.eq_ignore_ascii_case(section) {
            continue;
        }
        if entry_of(line).is_some_and(|(name, _)| name.eq_ignore_ascii_case(key)) {
            let old = line.split_once(['=', ':']).unwrap_or_default().1;
            *line = format!("{key} = {value}{}", split_comment(old).1);
            return lines.join(newline) + newline;
        }
        if !line.trim().is_empty() {
            end_of_section = Some(index + 1);
        }
    }

    match end_of_section {
        Some(index) => lines.insert(index, format!("{key} = {value}")),
        None => lines.extend([
            String::new(),
            format!("[{section}]"),
            format!("{key} = {value}"),
        ]),
    }
    lines.join(newline) + newline
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Some(true),
        "false" | "no" | "off" | "0" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_share_nothing() {
        for text in ["", DEFAULT, "[LiveMap]\nSharePosition = maybe\nShareName ="] {
            let config = Config::parse(text);
            assert!(!config.settings.share_position && !config.settings.share_name);
        }
        let config = Config::parse(DEFAULT);
        assert!(
            config.settings.show_guild_tag
                && config.settings.show_mount
                && config.settings.show_point_of_interest
                && config.settings.show_point_of_interest_button
        );
        assert!(config.settings.api_keys().is_empty() && config.settings.webhook_urls().is_empty());
    }

    #[test]
    fn reads_files_of_the_old_client() {
        let config = Config::parse(
            "[API]\r\napikey = AAA, BBB\r\n\r\n[Settings]\r\nclosewithgw2 = True\r\nhidemounts = True\r\nlang = de\r\n\
             [Webhooks]\r\nwebhook = https://discord.com/api/webhooks/1/a,http://insecure\r\nannounceraid = False\r\n",
        );
        assert_eq!(config.settings.api_keys(), ["AAA", "BBB"]);
        assert_eq!(
            config.settings.webhook_urls(),
            ["https://discord.com/api/webhooks/1/a"]
        );
        assert!(
            config.close_with_game
                && !config.settings.show_mount
                && !config.settings.announce_raids
        );
        assert_eq!(config.settings.language, Language::German);
    }

    #[test]
    fn ignores_explanations_after_a_value() {
        assert!(
            Config::parse("[Settings]\nCloseWithGw2 = True    ; Exit with the game")
                .close_with_game
        );
    }

    #[test]
    fn first_section_is_found_despite_a_byte_order_mark() {
        let text = "\u{feff}[LiveMap]\r\nSharePosition = True\r\n";
        assert!(Config::parse(text).settings.share_position);

        let changed = replace(text, "LiveMap", "SharePosition", "False");
        assert_eq!(changed, text.replace("True", "False"));
    }

    #[test]
    fn lists_can_have_several_lines() {
        let config = Config::parse(
            "[Webhooks]\nWebHook = https://a.test/1,\n  https://b.test/2, ; second\n\thttps://c.test/3\n  AnnounceRaid = False\n",
        );
        assert_eq!(
            config.settings.webhook_urls(),
            ["https://a.test/1", "https://b.test/2", "https://c.test/3"]
        );
        assert!(!config.settings.announce_raids);
    }

    #[test]
    fn comments_after_a_value_are_kept() {
        let changed = replace(
            "[LiveMap]\nSharePosition = False   ; Show it\n",
            "LiveMap",
            "SharePosition",
            "True",
        );
        assert_eq!(changed, "[LiveMap]\nSharePosition = True   ; Show it\n");
    }

    #[test]
    fn changes_only_one_entry() {
        let text = "; mine\r\n[API]\r\nAPIKey = AAA\r\n\r\n[LiveMap]\r\nshareposition = False\r\nShareName = False\r\n";
        let changed = replace(text, "LiveMap", "SharePosition", "True");
        assert_eq!(
            changed,
            text.replace("shareposition = False", "SharePosition = True")
        );
        assert!(
            Config::parse(&changed).settings.share_position
                && !Config::parse(&changed).settings.share_name
        );
    }

    #[test]
    fn adds_missing_entries_and_sections() {
        let changed = replace("[API]\nAPIKey = A\n", "LiveMap", "SharePosition", "True");
        assert!(Config::parse(&changed).settings.share_position);
        let changed = replace(
            "[LiveMap]\nShareName = True\n\n[API]\nAPIKey = A\n",
            "LiveMap",
            "SharePosition",
            "True",
        );
        let config = Config::parse(&changed);
        assert!(
            config.settings.share_position
                && config.settings.share_name
                && config.settings.api_keys() == ["A"]
        );
    }
}
