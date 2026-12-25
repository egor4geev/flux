use gpui::{AnyElement, IntoElement};

use crate::params::Param;
use crate::ui::params::{Corners, RowKind};

/// One parameter as a row: on its page, among the found or among the changed ones.
#[derive(IntoElement)]
pub struct ParamRow {
    pub(in crate::ui::params) param: Param,
    pub(in crate::ui::params) kind: RowKind,
    /// The control the page draws, and whether it takes the whole width.
    pub(in crate::ui::params) own: Option<(AnyElement, bool)>,
    /// The field takes the whole width, under the name.
    pub(in crate::ui::params) wide: bool,
    /// The keyboard is at it (the search).
    pub(in crate::ui::params) selected: bool,
    pub(in crate::ui::params) corners: Corners,
}
