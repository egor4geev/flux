use std::path::PathBuf;
use std::time::Instant;

use gpui::{Axis, Entity, EntityId, SharedString, Subscription};

use crate::terminal::model::panes::Pane;
use crate::terminal::ui::view::TerminalView;

/// One terminal tab.
pub struct TerminalGroup {
    /// The pane tree; `None` once the last pane is gone (the tab is about to be dropped).
    pub(in crate::terminal::ui::group) panes: Option<Pane<Entity<TerminalView>>>,
    /// The pane that has or last had focus: the tab is named after it.
    pub(in crate::terminal::ui::group) active: Entity<TerminalView>,
    /// The project root: new panes look up relative paths there.
    pub(in crate::terminal::ui::group) root: Option<PathBuf>,
    /// The bell rang in a pane that didn't have focus.
    pub(in crate::terminal::ui::group) bell: bool,
    /// A divider is being dragged: its line stays lit.
    pub(in crate::terminal::ui::group) resizing: bool,
    /// Why the last split couldn't start its shell; cleared by the next split.
    pub(in crate::terminal::ui::group) error: Option<SharedString>,
    /// The pane the last split added, the way it was split, and when: it slides in.
    pub(in crate::terminal::ui::group) appeared: Option<(EntityId, Axis, Instant)>,
    /// Subscriptions to the panes, dropped with their pane.
    pub(in crate::terminal::ui::group) subscriptions: Vec<(EntityId, Subscription)>,
}
