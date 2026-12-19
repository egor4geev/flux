use serde::{Deserialize, Serialize};

/// Whether a flow branch is lightweight chat work or heavy code/build work.
/// Code work waits on battery, counts toward the 1-code-session cap, and checks free disk space.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkKind {
    #[default]
    Chat,
    Code,
}
