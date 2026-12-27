use serde::{Deserialize, Serialize};

/// Visual kind of a saved board, used for the Kind filter and fallback icons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BoardCategory {
    Dashboard,
    Page,
    Analysis,
    Scene3d,
    Video,
    Memo,
    #[default]
    Board,
}
