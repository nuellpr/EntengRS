use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Language {
    Id,
    En,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Preferences {
    pub language: Language,
    pub theme: ThemeMode,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Language::Id,
            theme: ThemeMode::Dark,
        }
    }
}

impl Preferences {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let raw = serde_json::to_string_pretty(self)?;
        std::fs::write(path, raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_default_to_indonesian_and_dark_theme() {
        let prefs = Preferences::default();
        assert_eq!(prefs.language, Language::Id);
        assert_eq!(prefs.theme, ThemeMode::Dark);
    }

    #[test]
    fn preferences_round_trip_persistence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        let prefs = Preferences {
            language: Language::En,
            theme: ThemeMode::Light,
        };
        prefs.save(&path).unwrap();
        let loaded = Preferences::load(&path);
        assert_eq!(loaded, prefs);
    }
}
