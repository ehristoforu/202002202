use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zolt_core::address::SearchEngine;
use zolt_core::tab::Session;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub search_engine: SearchEngine,
    pub restore_session: bool,
    /// Maximum live content webviews. Clamped when used.
    pub max_live_tabs: usize,
    /// Background tabs sleep after this many seconds. Zero disables idle sleep.
    pub sleep_after_seconds: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_engine: SearchEngine::DuckDuckGo,
            restore_session: true,
            max_live_tabs: 6,
            sleep_after_seconds: 300,
        }
    }
}

impl Settings {
    pub fn live_tab_cap(&self) -> usize {
        self.max_live_tabs
            .clamp(zolt_core::memory::MIN_LIVE_TABS, 20)
    }

    pub fn idle_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.sleep_after_seconds.min(24 * 60 * 60))
    }
}

/// Small JSON profile beside the SQLite database. `ZOLT_PROFILE_DIR` enables
/// portable mode and is also used by the CI smoke runs.
pub struct Profile {
    dir: Option<PathBuf>,
    pub settings: Settings,
}

impl Profile {
    pub fn open() -> Self {
        let dir = profile_dir();
        if let Some(dir) = &dir {
            let _ = std::fs::create_dir_all(dir);
        }

        let (settings, settings_path) = match &dir {
            Some(dir) => {
                let path = dir.join("settings.json");
                let settings = read_json(&path).unwrap_or_default();
                (settings, Some(path))
            }
            None => (Settings::default(), None),
        };

        if let Some(path) = settings_path
            && !path.exists()
        {
            write_json(&path, &settings);
        }

        Self { dir, settings }
    }

    pub fn db_path(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|dir| dir.join("zolt.db"))
    }

    pub fn load_session(&self) -> Option<Session> {
        let dir = self.dir.as_ref()?;
        read_json(&dir.join("session.json"))
    }

    pub fn save_session(&self, session: &Session) {
        let Some(dir) = &self.dir else {
            return;
        };
        write_json(&dir.join("session.json"), session);
    }
}

fn profile_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("ZOLT_PROFILE_DIR") {
        return Some(PathBuf::from(dir));
    }

    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("Zolt"))
    }

    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .map(|base| base.join("zolt"))
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_json<T: Serialize>(path: &Path, value: &T) {
    let Ok(bytes) = serde_json::to_vec_pretty(value) else {
        return;
    };
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, bytes).is_err() {
        return;
    }
    if std::fs::rename(&tmp, path).is_err() {
        // Windows refuses to replace an existing file with rename.
        let _ = std::fs::remove_file(path);
        let _ = std::fs::rename(&tmp, path);
    }
}
