use std::time::Instant;

use gpui::SharedString;

use crate::editor::model::code_actions::{Group, RowAction};

pub(in crate::editor) struct Row {
    pub(in crate::editor) title: SharedString,
    pub(in crate::editor) group: Group,
    /// Offered but not applicable here, and why.
    pub(in crate::editor) disabled: Option<SharedString>,
    pub(in crate::editor) action: RowAction,
    /// When the row came with a server's answer, the popup already open: it fades in
    /// ([`motion::FADE`]). `None` for the rows there from the start.
    ///
    /// [`motion::FADE`]: crate::base::motion::FADE
    pub(in crate::editor) arrived: Option<Instant>,
}
