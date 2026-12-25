use flux_plugin::api::ui::Look;
use gpui::Subscription;

use crate::ui::view::FieldInput;

/// A text field of the view.
pub(in crate::ui::view) struct Field {
    pub(in crate::ui::view) input: FieldInput,
    /// How it is drawn (API 0.12): a search, a page's title or text, a field over the landscape.
    pub(in crate::ui::view) look: Option<Look>,
    /// A password (API 0.5): masked.
    pub(in crate::ui::view) secret: bool,
    /// The text the plugin last gave: a new view replaces what the user typed only when the
    /// plugin's text changes.
    pub(in crate::ui::view) plugin_text: String,
    /// The text the view itself put into the field: its `Changed` is not the user's.
    pub(in crate::ui::view) echo: Option<String>,
    /// What the user typed, as the plugin heard it since its last text: a view with one of these
    /// answers the typing, late, and doesn't replace it.
    pub(in crate::ui::view) heard: Vec<String>,
    pub(in crate::ui::view) _subscription: Subscription,
}
