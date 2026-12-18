use std::time::Instant;

use gpui::SharedString;

use crate::editor::ui::code_actions::{Group, RowAction};

pub(in crate::editor::ui::code_actions) struct Row {
    pub(in crate::editor::ui::code_actions) title: SharedString,
    pub(in crate::editor::ui::code_actions) group: Group,
    /// Offered but not applicable here, and why.
    pub(in crate::editor::ui::code_actions) disabled: Option<SharedString>,
    pub(in crate::editor::ui::code_actions) action: RowAction,
    /// When the row came with a server's answer, the popup already open: it fades in
    /// ([`motion::FADE`]). `None` for the rows there from the start.
    ///
    /// [`motion::FADE`]: crate::base::motion::FADE
    pub(in crate::editor::ui::code_actions) arrived: Option<Instant>,
}
