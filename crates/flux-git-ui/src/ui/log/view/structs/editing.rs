use gpui::{Entity, Pixels, Point, Subscription};

use crate::ui::log::view::FilterKind;
use flux_base::input::TextInput;

/// The value being typed for a filter.
pub(in crate::ui::log::view) struct Editing {
    pub(in crate::ui::log::view) kind: FilterKind,
    pub(in crate::ui::log::view) input: Entity<TextInput>,
    /// Under its filter.
    pub(in crate::ui::log::view) position: Point<Pixels>,
    /// What was typed isn't a date.
    pub(in crate::ui::log::view) wrong: bool,
    pub(in crate::ui::log::view) _subscription: Subscription,
}
