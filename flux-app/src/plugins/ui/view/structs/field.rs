use gpui::Subscription;

use crate::plugins::ui::view::FieldInput;

/// A text field of the view.
pub(in crate::plugins::ui::view) struct Field {
    pub(in crate::plugins::ui::view) input: FieldInput,
    /// A password (API 0.5): masked.
    pub(in crate::plugins::ui::view) secret: bool,
    /// The text the plugin last gave: a new view replaces what the user typed only when the
    /// plugin's text changes.
    pub(in crate::plugins::ui::view) plugin_text: String,
    /// The text the view itself put into the field: its `Changed` is not the user's.
    pub(in crate::plugins::ui::view) echo: Option<String>,
    pub(in crate::plugins::ui::view) _subscription: Subscription,
}
