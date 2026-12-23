//! Translates the presence. All versions of GW2RPC share the same files.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Languages the presence can be shown in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    English,
    German,
    Spanish,
    French,
    Portuguese,
}

impl Language {
    pub const ALL: [Self; 5] = [
        Self::English,
        Self::German,
        Self::Spanish,
        Self::French,
        Self::Portuguese,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::German => "German",
            Self::Spanish => "Spanish",
            Self::French => "French",
            Self::Portuguese => "Portuguese",
        }
    }

    /// Finds a language by its code, such as "de" or "pt-BR".
    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Self::English),
            "de" => Some(Self::German),
            "es" => Some(Self::Spanish),
            "fr" => Some(Self::French),
            "pt-br" => Some(Self::Portuguese),
            _ => None,
        }
    }

    /// The language to request map names in. The API does not offer Portuguese.
    pub fn api_code(self) -> &'static str {
        match self {
            Self::English | Self::Portuguese => "en",
            Self::German => "de",
            Self::Spanish => "es",
            Self::French => "fr",
        }
    }

    fn catalog(self) -> &'static str {
        match self {
            Self::English => "",
            Self::German => include_str!("../../locales/de/LC_MESSAGES/base.po"),
            Self::Spanish => include_str!("../../locales/es/LC_MESSAGES/base.po"),
            Self::French => include_str!("../../locales/fr/LC_MESSAGES/base.po"),
            Self::Portuguese => include_str!("../../locales/pt-Br/LC_MESSAGES/base.po"),
        }
    }
}

/// Translates texts to one language. Unknown texts are returned unchanged.
#[derive(Debug)]
pub struct Localizer {
    pub language: Language,
    translations: HashMap<String, String>,
}

impl Localizer {
    pub fn new(language: Language) -> Self {
        Self {
            language,
            translations: parse_po(language.catalog()),
        }
    }

    pub fn get<'a>(&'a self, text: &'a str) -> &'a str {
        self.translations.get(text).map_or(text, String::as_str)
    }
}

/// Reads the simple msgid/msgstr pairs of a gettext .po file.
fn parse_po(content: &str) -> HashMap<String, String> {
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut in_id = true;

    for line in content.lines().map(str::trim) {
        if line.starts_with("msgid ") {
            entries.push(Default::default());
            in_id = true;
        } else if line.starts_with("msgstr ") {
            in_id = false;
        } else if !line.starts_with('"') {
            continue;
        }

        if let Some((id, text)) = entries.last_mut() {
            append_quoted(if in_id { id } else { text }, line);
        }
    }

    // Untranslated entries are skipped, so that lookups fall back to the original.
    entries.retain(|(id, text)| !id.is_empty() && !text.is_empty());
    entries.into_iter().collect()
}

fn append_quoted(target: &mut String, line: &str) {
    let (Some(start), Some(end)) = (line.find('"'), line.rfind('"')) else {
        return;
    };

    let mut chars = line.get(start + 1..end).unwrap_or_default().chars();

    while let Some(char) = chars.next() {
        target.push(match char {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some(other) => other,
                None => '\\',
            },
            other => other,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiline_and_escaped_texts() {
        let result = parse_po(concat!(
            "msgid \"\"\nmsgstr \"\"\n\"Header: x\\n\"\n\n#: a.py:1\nmsgid \"in \"\nmsgstr \"dans \"\n\n",
            "msgid \"\"\n\"long \"\n\"text\"\nmsgstr \"\"\n\"a \\\"b\\\"\\n\"\n\"c\"\n\n",
            "msgid \"empty\"\nmsgstr \"\"\n"
        ));

        assert_eq!(result.len(), 2);
        assert_eq!(result["in "], "dans ");
        assert_eq!(result["long text"], "a \"b\"\nc");
    }

    #[test]
    fn every_language_has_its_translations() {
        assert_eq!(
            Localizer::new(Language::English).get("Guardian"),
            "Guardian"
        );
        assert_eq!(Localizer::new(Language::German).get("Guardian"), "Wächter");

        for language in Language::ALL.into_iter().skip(1) {
            assert!(
                Localizer::new(language).translations.len() > 50,
                "{language:?}"
            );
        }
    }
}
