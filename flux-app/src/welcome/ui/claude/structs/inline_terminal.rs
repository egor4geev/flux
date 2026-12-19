use gpui::Entity;

use crate::terminal::TerminalView;

pub(in crate::welcome::ui::claude) struct InlineTerminal {
    pub(in crate::welcome::ui::claude) agent_id: String,
    pub(in crate::welcome::ui::claude) header: String,
    pub(in crate::welcome::ui::claude) view: Entity<TerminalView>,
}
