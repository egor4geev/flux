use gpui::{Entity, Subscription};

use crate::terminal::ui::group::TerminalGroup;

pub(in crate::terminal::ui::panel) struct PanelTab {
    pub(in crate::terminal::ui::panel) group: Entity<TerminalGroup>,
    pub(in crate::terminal::ui::panel) _subscription: Subscription,
}
