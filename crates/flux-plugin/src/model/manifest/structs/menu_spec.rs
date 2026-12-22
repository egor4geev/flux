use serde::Deserialize;

use crate::api::{MenuLocation, MenuWhen};

/// An item of a context menu: runs one of the plugin's commands on what the menu was opened on
/// (the command's context says what).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct MenuSpec {
    /// One of the plugin's `[[commands]]`: its title is the item's label.
    pub command: String,
    pub location: MenuLocation,
    /// Shown only then; always by default.
    pub when: Option<MenuWhen>,
}
