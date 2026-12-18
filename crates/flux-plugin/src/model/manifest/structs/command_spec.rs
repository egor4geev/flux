use serde::Deserialize;

use crate::model::manifest::shown;

/// A command: the palette shows «category: title», keys run it, and it comes to the plugin's
/// `run-command`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct CommandSpec {
    pub id: String,
    pub title: String,
    /// The palette's chip; the plugin's name by default.
    pub category: Option<String>,
    /// A default shortcut in gpui's notation (`alt-cmd-shift-t`); a key Flux already uses is not
    /// taken.
    pub keys: Option<String>,
    /// Shown in the command palette (API 0.3: `palette = false` for a command only a
    /// notification's action, a settings button or a status bar item runs).
    #[serde(default = "shown")]
    pub palette: bool,
}
