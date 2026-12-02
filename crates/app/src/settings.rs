use serde::{Deserialize, Serialize};
use zolt_core::address::SearchEngine;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub search_engine: SearchEngine,
    pub restore_session: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_engine: SearchEngine::DuckDuckGo,
            restore_session: true,
        }
    }
}
