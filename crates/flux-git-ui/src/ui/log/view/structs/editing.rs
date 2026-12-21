use gpui::{Entity, Subscription};

use crate::ui::log::view::FilterKind;
use flux_base::input::TextInput;

/// The value being typed in the filter bar.
pub(in crate::ui::log::view) struct Editing {
    pub(in crate::ui::log::view) kind: FilterKind,
    pub(in crate::ui::log::view) input: Entity<TextInput>,
    pub(in crate::ui::log::view) _subscription: Subscription,
}
