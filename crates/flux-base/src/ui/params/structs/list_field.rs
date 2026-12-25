use gpui::{SharedString, Subscription, Task};

use crate::params::Param;
use crate::ui::params::ListItem;

/// The state of a list's row: a field for each of its strings, kept while the row is drawn.
pub(in crate::ui::params) struct ListField {
    pub(in crate::ui::params) items: Vec<ListItem>,
    /// The number of the next one.
    pub(in crate::ui::params) next: usize,
    pub(in crate::ui::params) param: Param,
    pub(in crate::ui::params) dirty: bool,
    pub(in crate::ui::params) error: Option<SharedString>,
    pub(in crate::ui::params) saving: Option<Task<()>>,
    pub(in crate::ui::params) _release: Subscription,
}
