//! Backend text catalog (Bahasa Indonesia / English) for user-facing content
//! produced by Rust: tweak catalog, scan findings, preview labels, action
//! results, and repair summaries.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::ui::preferences::Language;

const ID_CATALOG: &str = include_str!("../locales/backend/id.json");
const EN_CATALOG: &str = include_str!("../locales/backend/en.json");

fn parse(raw: &str) -> HashMap<String, String> {
    serde_json::from_str(raw).expect("katalog bahasa backend harus JSON valid")
}

fn catalog(lang: Language) -> &'static HashMap<String, String> {
    static ID: OnceLock<HashMap<String, String>> = OnceLock::new();
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    match lang {
        Language::Id => ID.get_or_init(|| parse(ID_CATALOG)),
        Language::En => EN.get_or_init(|| parse(EN_CATALOG)),
    }
}

/// Resolves the optional `lang` command argument, defaulting to Indonesian.
pub fn lang_or_default(lang: Option<Language>) -> Language {
    lang.unwrap_or(Language::Id)
}

/// Looks up `key` for `lang`, returning `None` when the key is absent.
pub fn try_tr(lang: Language, key: &str) -> Option<&'static str> {
    catalog(lang).get(key).map(|s| s.as_str())
}

/// Looks up `key` for `lang` and falls back to the key itself when missing.
pub fn tr(lang: Language, key: &str) -> String {
    try_tr(lang, key).unwrap_or(key).to_string()
}

/// Looks up `key` and replaces `{name}` placeholders with the supplied values.
pub fn tr_args(lang: Language, key: &str, args: &[(&str, &str)]) -> String {
    let mut out = tr(lang, key);
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholder_names(text: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut rest = text;
        while let Some(start) = rest.find('{') {
            let after = &rest[start + 1..];
            if let Some(end) = after.find('}') {
                names.push(after[..end].to_string());
                rest = &after[end + 1..];
            } else {
                break;
            }
        }
        names.sort();
        names
    }

    #[test]
    fn id_and_en_catalogs_have_identical_keys_and_placeholders() {
        let id: HashMap<String, String> = parse(ID_CATALOG);
        let en: HashMap<String, String> = parse(EN_CATALOG);
        let mut id_keys: Vec<&String> = id.keys().collect();
        let mut en_keys: Vec<&String> = en.keys().collect();
        id_keys.sort();
        en_keys.sort();
        assert_eq!(
            id_keys, en_keys,
            "katalog id dan en harus punya key yang sama"
        );
        for (key, id_val) in &id {
            let en_val = &en[key];
            assert!(!id_val.trim().is_empty(), "nilai id kosong untuk {key}");
            assert!(!en_val.trim().is_empty(), "nilai en kosong untuk {key}");
            assert_eq!(
                placeholder_names(id_val),
                placeholder_names(en_val),
                "placeholder berbeda untuk {key}"
            );
        }
    }

    #[test]
    fn tr_args_replaces_placeholders() {
        let text = tr_args(Language::En, "dns.applied", &[("primary", "1.1.1.1")]);
        assert_eq!(text, "DNS successfully set to 1.1.1.1.");
        let id_text = tr_args(Language::Id, "dns.applied", &[("primary", "1.1.1.1")]);
        assert_eq!(id_text, "DNS berhasil diatur ke 1.1.1.1.");
    }

    #[test]
    fn unknown_key_falls_back_to_key() {
        assert_eq!(tr(Language::En, "tidak.ada.key"), "tidak.ada.key");
        assert!(try_tr(Language::Id, "tidak.ada.key").is_none());
    }
}
