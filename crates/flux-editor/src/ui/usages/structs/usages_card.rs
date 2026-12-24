use std::rc::Rc;

use flux_base::input::TextInput;
use gpui::{App, Entity, Subscription, UniformListScrollHandle, Window};

use crate::locations::{Entry, ListKind, LocationRow, NavTarget};
use crate::navigation::Place;

/// Opens the chosen place; the second is where the cursor was, for Back.
pub type ConfirmPlace = Rc<dyn Fn(NavTarget, Option<Place>, &mut Window, &mut App)>;

/// The card with the places.
pub struct UsagesCard {
    pub(in crate::ui::usages) kind: ListKind,
    /// `None` — the server hasn't answered yet.
    pub(in crate::ui::usages) rows: Option<Vec<LocationRow>>,
    /// What the filter leaves of them.
    pub(in crate::ui::usages) entries: Vec<Entry>,
    /// Among the entries; always a place, unless there is none.
    pub(in crate::ui::usages) selected: usize,
    pub(in crate::ui::usages) input: Entity<TextInput>,
    pub(in crate::ui::usages) scroll: UniformListScrollHandle,
    pub(in crate::ui::usages) on_confirm: ConfirmPlace,
    /// Where the cursor was: Back returns there.
    pub(in crate::ui::usages) origin: Option<Place>,
    pub(in crate::ui::usages) _subscription: Subscription,
}
