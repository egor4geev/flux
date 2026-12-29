use serde::{Deserialize, Serialize};

/// Legacy preference retained for reading existing chat decks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlacementPreference {
    #[default]
    Auto,
    Side,
    Top,
}
