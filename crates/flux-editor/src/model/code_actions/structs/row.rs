use std::time::Instant;

use gpui::SharedString;

use crate::model::code_actions::{Group, RowAction};

pub struct Row {
    pub(crate) title: SharedString,
    pub(crate) group: Group,
    /// Offered but not applicable here, and why.
    pub(crate) disabled: Option<SharedString>,
    pub(crate) action: RowAction,
    /// When the row came with a server's answer, the popup already open: it fades in
    /// ([`motion::FADE`]). `None` for the rows there from the start.
    ///
    /// [`motion::FADE`]: flux_base::motion::FADE
    pub(crate) arrived: Option<Instant>,
}
