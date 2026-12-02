use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zolt_core::address::SearchEngine;
use zolt_core::tab::Session;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    Auto,
    En,
    Ru,
}

impl Language {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::En => "en",
            Self::Ru => "ru",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub search_engine: SearchEngine,
    pub restore_session: bool,
    /// Maximum live content webviews. Clamped when used.
    pub max_live_tabs: usize,
    /// Background tabs sleep after this many seconds. Zero disables idle sleep.
    pub sleep_after_seconds: u64,
    /// Block top-level navigations to known tracker hosts.
    pub block_trackers: bool,
    /// Strip utm_* and click identifiers from navigations.
    pub strip_tracking_params: bool,
    /// Send DNT and Sec-GPC request headers.
    pub do_not_track: bool,
    /// Reject media playback without a user gesture.
    pub block_autoplay: bool,
    /// Inject JavaScript files from the profile `extensions` directory.
    pub user_scripts: bool,
    pub theme: Theme,
    pub language: Language,
    /// Upgrade typed http:// addresses to https://.
    pub https_only: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_engine: SearchEngine::DuckDuckGo,
            restore_session: true,
            max_live_tabs: 6,
            sleep_after_seconds: 300,
            block_trackers: true,
            strip_tracking_params: true,
            do_not_track: true,
            block_autoplay: true,
            user_scripts: true,
            theme: Theme::System,
            language: Language::Auto,
            https_only: true,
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

    pub fn save_settings(&self) {
        let Some(dir) = &self.dir else {
            return;
        };
        write_json(&dir.join("settings.json"), &self.settings);
    }

    /// Plain JavaScript files from `<profile>/extensions`, injected into every
    /// content page. This is a user-script system, not WebExtensions.
    pub fn user_scripts(&self) -> Vec<String> {
        let Some(dir) = self.dir.as_ref().map(|dir| dir.join("extensions")) else {
            return Vec::new();
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "js"))
            .collect();
        paths.sort();
        paths
            .into_iter()
            .take(16)
            .filter_map(|path| {
                let size = std::fs::metadata(&path).ok()?.len();
                (size <= 64 * 1024)
                    .then(|| std::fs::read_to_string(&path).ok())
                    .flatten()
            })
            .collect()
    }

    pub fn download_dir(&self) -> Option<PathBuf> {
        let dir = self.dir.as_ref()?.join("downloads");
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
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
