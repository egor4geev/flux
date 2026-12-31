use gpui::{Entity, Subscription};

use crate::base::input::TextInput;

/// A watch whose expression is being changed in its place.
pub(in crate::debug::ui::panel) struct EditedWatch {
    pub(in crate::debug::ui::panel) index: usize,
    pub(in crate::debug::ui::panel) input: Entity<TextInput>,
    pub(in crate::debug::ui::panel) _left: Subscription,
}
