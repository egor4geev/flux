use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeMode {
    #[serde(rename = "dark")]
    VDark,
    #[serde(rename = "light")]
    VLight,
}
