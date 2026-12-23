//! Translates the texts of the presence. The translations are shared with the Blish HUD module.

use std::collections::HashMap;

pub struct Translator {
    texts: HashMap<String, String>,
    /// The language to request names of maps in. The API does not offer Portuguese.
    pub api_language: &'static str,
}

impl Translator {
    /// Falls back to English for languages that are not supported.
    pub fn new(language: &str) -> Self {
        let (file, api_language) = match language.to_ascii_lowercase().as_str() {
            "de" => (include_str!("../../locales/de/LC_MESSAGES/base.po"), "de"),
            "es" => (include_str!("../../locales/es/LC_MESSAGES/base.po"), "es"),
            "fr" => (include_str!("../../locales/fr/LC_MESSAGES/base.po"), "fr"),
            "pt-br" => (include_str!("../../locales/pt-Br/LC_MESSAGES/base.po"), "en"),
            _ => ("", "en"),
        };
        Self { texts: parse(file), api_language }
    }

    /// Returns the text itself if there is no translation.
    pub fn get<'a>(&'a self, text: &'a str) -> &'a str {
        self.texts.get(text).map_or(text, String::as_str)
    }
}

/// Reads the pairs of msgid and msgstr of a gettext file.
fn parse(file: &str) -> HashMap<String, String> {
    let mut texts = HashMap::new();
    let (mut id, mut text) = (String::new(), String::new());
    let mut in_id = true;

    for line in file.lines().map(str::trim).chain(["msgid \"\""]) {
        let quoted = if let Some(rest) = line.strip_prefix("msgid ") {
            // Entries without a translation are left out, so that the original is used.
            if !id.is_empty() && !text.is_empty() {
                texts.insert(std::mem::take(&mut id), std::mem::take(&mut text));
            }
            id.clear();
            text.clear();
            in_id = true;
            rest
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            in_id = false;
            rest
        } else if line.starts_with('"') {
            line
        } else {
            continue;
        };
        // The strings use the same escape sequences as JSON.
        let part: String = serde_json::from_str(quoted).unwrap_or_default();
        if in_id { &mut id } else { &mut text }.push_str(&part);
    }
    texts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiline_and_escaped_texts() {
        let texts = parse(
            "msgid \"\"\nmsgstr \"\"\n\"Header\\n\"\n\n#: a:1\nmsgid \"in \"\nmsgstr \"dans \"\n\nmsgid \"\"\n\"long \"\n\"text\"\nmsgstr \"\"\n\"a \\\"b\\\"\"\n\nmsgid \"empty\"\nmsgstr \"\"\n",
        );
        assert_eq!(texts.len(), 2);
        assert_eq!(texts["in "], "dans ");
        assert_eq!(texts["long text"], "a \"b\"");
    }

    #[test]
    fn supports_all_languages() {
        for (language, expected) in [
            ("de", "bekämpft "),
            ("fr", "en combat contre "),
            ("es", "luchando "),
            ("pt-br", "Lutando "),
            ("xx", "fighting "),
        ] {
            assert_eq!(Translator::new(language).get("fighting "), expected);
        }
    }
}
