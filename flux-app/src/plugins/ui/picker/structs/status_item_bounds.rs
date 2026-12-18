use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{Bounds, Pixels, SharedString, WindowId};

/// Where the plugins' status bar items were drawn last, per window: a picker opens above one.
/// Written at every frame through the cell (changing a global itself would wake its observers).
#[derive(Default)]
pub(in crate::plugins::ui::picker) struct StatusItemBounds(
    pub(in super::super) RefCell<HashMap<(WindowId, SharedString, SharedString), Bounds<Pixels>>>,
);
