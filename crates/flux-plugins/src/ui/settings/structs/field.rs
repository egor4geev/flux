use flux_plugin::manifest::SettingSpec;
use gpui::SharedString;
use serde_json::Value;

use crate::ui::settings::FieldState;

pub(in crate::ui::settings) struct Field {
    pub(in crate::ui::settings) spec: SettingSpec,
    pub(in crate::ui::settings) state: FieldState,
    /// Why the typed value isn't saved: not a number, out of range; a secret that couldn't be.
    pub(in crate::ui::settings) error: Option<SharedString>,
    /// The value the fields were filled with or saved: a different stored one — the plugin wrote
    /// it (`settings.set`) — refills them.
    pub(in crate::ui::settings) synced: Value,
}
