use gpui::{Entity, Subscription};

use crate::base::input::TextInput;
use crate::git::ui::log::view::FilterKind;

/// The value being typed in the filter bar.
pub(in crate::git::ui::log::view) struct Editing {
    pub(in crate::git::ui::log::view) kind: FilterKind,
    pub(in crate::git::ui::log::view) input: Entity<TextInput>,
    pub(in crate::git::ui::log::view) _subscription: Subscription,
}
