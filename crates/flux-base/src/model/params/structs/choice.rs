use gpui::SharedString;
use serde_json::Value;

use crate::icons::IconName;

/// One of the values a parameter may have.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub value: Value,
    pub label: SharedString,
    /// What it means, in a sentence; may be empty.
    pub detail: SharedString,
    pub icon: Option<IconName>,
}
