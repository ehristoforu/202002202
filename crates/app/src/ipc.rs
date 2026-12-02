use serde::{Deserialize, Serialize};

use zolt_core::tab::TabId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanelKind {
    Bookmarks,
    History,
    Downloads,
    Settings,
    Menu,
    Site,
}

/// Commands accepted from the trusted UI. Anything else is ignored.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum IpcCommand {
    Navigate {
        input: String,
    },
    Back,
    Forward,
    Reload,
    NewTab,
    NewPrivateTab,
    CloseTab {
        id: TabId,
    },
    ActivateTab {
        id: TabId,
    },
    ShowPanel {
        kind: PanelKind,
    },
    ClosePanel,
    ToggleBookmark,
    RemoveBookmark {
        url: String,
    },
    ClearHistory,
    OpenUrl {
        url: String,
    },
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Find {
        query: String,
        forward: bool,
        first: bool,
    },
    OpenFind,
    CloseFind,
    ClearDownloads,
    ToggleMute,
    UpdateSettings {
        settings: serde_json::Value,
    },
    ReopenTab,
    NextTab,
    PrevTab,
    ActivateIndex {
        index: usize,
    },
    ToggleFullscreen,
    Print,
    DevTools,
    ToggleReader,
    TogglePin {
        id: TabId,
    },
    DuplicateTab,
    MoveTab {
        id: TabId,
        index: usize,
    },
    ToggleSplit,
    OpenDownload {
        path: String,
        folder: bool,
    },
    ImportBookmarks,
    UnlockCopy,
    ClearSiteData,
    Suggest {
        query: String,
    },
    UiReady,
    UiError {
        message: String,
    },
}
