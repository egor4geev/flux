use gpui::{AnyElement, IntoElement, SharedString};

use crate::params::Param;
use crate::ui::params::{Item, Slot};

/// The parameters of a page: sections by their headings, cards, rows, and the page's own parts among them.
#[derive(IntoElement)]
pub struct ParamList {
    pub(in crate::ui::params) params: Vec<Param>,
    /// The controls the page draws, by the parameter's id; `true` — under the name, over the whole width.
    pub(in crate::ui::params) own: Vec<(SharedString, AnyElement, bool)>,
    /// The parameters whose fields take the whole width.
    pub(in crate::ui::params) wide: Vec<SharedString>,
    /// What stands under a parameter's row in its card.
    pub(in crate::ui::params) after: Vec<(SharedString, Item)>,
    /// What stands around the cards of a section, by its heading.
    pub(in crate::ui::params) around: Vec<(SharedString, Slot, AnyElement)>,
}
