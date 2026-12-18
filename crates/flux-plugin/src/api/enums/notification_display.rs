//! How the plugin's notifications show by default (the user changes it in Settings →
//! Notifications).

use serde::Deserialize;

/// How the plugin's notifications show by default (the user changes it in Settings →
/// Notifications).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationDisplay {
    /// A card that goes away by itself.
    #[default]
    Balloon,
    /// A card that stays until closed.
    Sticky,
    /// The Notifications window only.
    Log,
    Hidden,
}
