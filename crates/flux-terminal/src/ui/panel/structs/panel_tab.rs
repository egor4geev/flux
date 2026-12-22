use gpui::{Entity, Subscription};

use crate::ui::group::TerminalGroup;

pub(in crate::ui::panel) struct PanelTab {
    pub(in crate::ui::panel) group: Entity<TerminalGroup>,
    pub(in crate::ui::panel) _subscription: Subscription,
}
