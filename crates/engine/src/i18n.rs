use std::collections::BTreeMap;

/// English-keyed translation catalog compatible with `storytold/craft-i18n` TSV files.
/// Missing translations always fall back cleanly to the English source key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    pub lang: String,
    pub pseudo: bool,
    entries: BTreeMap<String, String>,
}

impl Catalog {
    #[must_use]
    pub fn english() -> Self {
        Self { lang: "en".to_owned(), pseudo: false, entries: BTreeMap::new() }
    }

    #[must_use]
    pub fn pseudo() -> Self {
        Self { lang: "pseudo".to_owned(), pseudo: true, entries: BTreeMap::new() }
    }

    /// Parse a tab-separated (`english_key\ttranslation`) catalog.
    /// Blank lines and lines starting with `#` are ignored.
    #[must_use]
    pub fn from_tsv(lang: impl Into<String>, tsv: &str) -> Self {
        let mut entries = BTreeMap::new();
        for line in tsv.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('\t') {
                let k = key.trim();
                let v = value.trim();
                if !k.is_empty() && !v.is_empty() {
                    entries.insert(k.to_owned(), v.to_owned());
                }
            }
        }
        Self { lang: lang.into(), pseudo: false, entries }
    }

    #[must_use]
    pub fn translate(&self, english_key: &str) -> String {
        if self.pseudo {
            return pseudo_localise(english_key);
        }
        self.entries.get(english_key).cloned().unwrap_or_else(|| english_key.to_owned())
    }
}

/// Deterministic pseudo-localisation for `--lang pseudo` layout and truncation testing.
/// Wraps strings in `[...]` and accents ASCII vowels so untranslated strings stand out.
#[must_use]
pub fn pseudo_localise(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    out.push('[');
    for ch in input.chars() {
        let mapped = match ch {
            'a' => 'ȧ',
            'e' => 'ḗ',
            'i' => 'ī',
            'o' => 'ǿ',
            'u' => 'ŭ',
            'A' => 'Ȧ',
            'E' => 'Ḗ',
            'I' => 'Ī',
            'O' => 'Ǿ',
            'U' => 'Ŭ',
            other => other,
        };
        out.push(mapped);
    }
    out.push(']');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsv_catalog_translates_known_keys_and_falls_back_to_english() {
        let tsv = "# PuppetCraft Spanish sample\nNew Project\tNuevo Proyecto\nSave\tGuardar\n";
        let cat = Catalog::from_tsv("es", tsv);
        assert_eq!(cat.translate("New Project"), "Nuevo Proyecto");
        assert_eq!(cat.translate("Untranslated Label"), "Untranslated Label");
    }

    #[test]
    fn pseudo_catalog_wraps_and_expands_text() {
        let cat = Catalog::pseudo();
        let out = cat.translate("Stage");
        assert!(out.starts_with('[') && out.ends_with(']'));
        assert_ne!(out, "[Stage]");
        assert_eq!(cat.translate(""), "[]");
        assert_eq!(cat.translate("🎭 日本語"), "[🎭 日本語]");
    }

    #[test]
    fn tsv_catalog_handles_malformed_and_large_inputs() {
        let mut tsv = String::from("# comment\n\nno-tab-line\n\tempty-key\nempty-val\t\n");
        for i in 0..2000_u32 {
            tsv.push_str(&format!("Key {i}\tValor {i}\r\n"));
        }
        let cat = Catalog::from_tsv("es", &tsv);
        assert_eq!(cat.translate("Key 0"), "Valor 0");
        assert_eq!(cat.translate("Key 1999"), "Valor 1999");
        assert_eq!(cat.translate("no-tab-line"), "no-tab-line");
    }
}
