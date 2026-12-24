use gpui::{Entity, FocusHandle, Subscription};

use crate::input::TextInput;

/// A string of a list's row.
pub(in crate::ui::params) struct ListItem {
    /// Its own: the ids of the elements don't move when another one goes away.
    pub(in crate::ui::params) number: usize,
    pub(in crate::ui::params) input: Entity<TextInput>,
    /// Tab comes here and goes on to the input, which is no tab stop itself.
    pub(in crate::ui::params) stop: FocusHandle,
    pub(in crate::ui::params) _subscriptions: [Subscription; 3],
}
