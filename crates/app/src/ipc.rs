use serde::Deserialize;

/// Commands accepted from the trusted UI. Anything else is ignored.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum IpcCommand {
    Navigate { input: String },
    Back,
    Forward,
    Reload,
}
