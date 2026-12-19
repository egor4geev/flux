use gpui::{Entity, Subscription};

use crate::base::input::TextInput;

/// A text field and the subscription to its changes.
pub(in crate::plugins::ui::settings) struct Row {
    pub(in crate::plugins::ui::settings) input: Entity<TextInput>,
    pub(in crate::plugins::ui::settings) _subscription: Subscription,
}
