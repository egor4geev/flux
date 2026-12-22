use gpui::Entity;

use crate::terminal::TerminalView;

pub(in crate::welcome::ui::agents) struct InlineTerminal {
    pub(in crate::welcome::ui::agents) agent_id: String,
    pub(in crate::welcome::ui::agents) header: String,
    pub(in crate::welcome::ui::agents) view: Entity<TerminalView>,
}
