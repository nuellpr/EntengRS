use std::path::{Path, PathBuf};

/// Local filesystem paths used by EntengRS for SQLite history, backups, and quarantine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub root: PathBuf,
    pub db_path: PathBuf,
    pub backups_dir: PathBuf,
    pub quarantine_dir: PathBuf,
    pub preferences_path: PathBuf,
}

impl AppPaths {
    /// Resolves local data directories from `ENTENGRS_DATA_DIR` or `%LOCALAPPDATA%\EntengRS`.
    pub fn resolve() -> std::io::Result<Self> {
        let root = if let Ok(custom) = std::env::var("ENTENGRS_DATA_DIR") {
            let trimmed = custom.trim();
            if !trimmed.is_empty() {
                PathBuf::from(trimmed)
            } else {
                default_local_app_data_root()
            }
        } else {
            default_local_app_data_root()
        };
        Self::from_root(&root)
    }

    /// Creates an `AppPaths` rooted at `root` and ensures required directories exist.
    pub fn from_root(root: &Path) -> std::io::Result<Self> {
        let backups_dir = root.join("backups");
        let quarantine_dir = root.join("quarantine");
        std::fs::create_dir_all(root)?;
        std::fs::create_dir_all(&backups_dir)?;
        std::fs::create_dir_all(&quarantine_dir)?;

        Ok(Self {
            root: root.to_path_buf(),
            db_path: root.join("enteng.db"),
            backups_dir,
            quarantine_dir,
            preferences_path: root.join("preferences.json"),
        })
    }
}

fn default_local_app_data_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("EntengRS")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_root_creates_required_directories() {
        let dir = tempfile::tempdir().expect("tempdir");
        let paths = AppPaths::from_root(dir.path()).expect("AppPaths::from_root");
        assert!(paths.root.exists());
        assert!(paths.backups_dir.exists());
        assert!(paths.quarantine_dir.exists());
        assert_eq!(paths.db_path, dir.path().join("enteng.db"));
        assert_eq!(paths.preferences_path, dir.path().join("preferences.json"));
    }
}
