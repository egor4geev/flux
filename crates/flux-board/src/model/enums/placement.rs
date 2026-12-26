use serde::{Deserialize, Serialize};

/// The place the user chose in the chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    Hidden,
    #[default]
    Thumbnail,
    Side,
    Top,
    Full,
}
