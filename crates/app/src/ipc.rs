use serde::Deserialize;

use zolt_core::tab::TabId;

/// Commands accepted from the trusted UI. Anything else is ignored.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum IpcCommand {
    Navigate { input: String },
    Back,
    Forward,
    Reload,
    NewTab,
    CloseTab { id: TabId },
    ActivateTab { id: TabId },
}
