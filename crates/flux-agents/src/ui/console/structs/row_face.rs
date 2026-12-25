use flux_agent::AgentDescriptor;
use gpui::SharedString;

use crate::model::console::RowState;

/// What a row of a session is drawn of.
pub(in crate::ui::console) struct RowFace {
    pub(in crate::ui::console) title: SharedString,
    pub(in crate::ui::console) agent: Option<AgentDescriptor>,
    pub(in crate::ui::console) state: RowState,
}
