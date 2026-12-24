use std::path::PathBuf;
use std::time::Instant;

use gpui::{Axis, Entity, EntityId, SharedString, Subscription};

use crate::model::panes::Pane;
use crate::model::start_failure::StartFailure;
use crate::ui::view::TerminalView;

/// One terminal tab.
pub struct TerminalGroup {
    /// The pane tree; `None` once the last pane is gone (the tab is about to be dropped).
    pub(in crate::ui::group) panes: Option<Pane<Entity<TerminalView>>>,
    /// The pane that has or last had focus: the tab is named after it.
    pub(in crate::ui::group) active: Entity<TerminalView>,
    /// The project root: new panes look up relative paths there.
    pub(in crate::ui::group) root: Option<PathBuf>,
    /// The bell rang in a pane that didn't have focus.
    pub(in crate::ui::group) bell: bool,
    /// A divider is being dragged: its line stays lit.
    pub(in crate::ui::group) resizing: bool,
    /// The name the user gave the tab; it lives as long as the tab does.
    pub(in crate::ui::group) name: Option<SharedString>,
    /// Why the last split couldn't start its shell, and the way it was split: a card stands where the pane would.
    pub(in crate::ui::group) failure: Option<(StartFailure, Axis)>,
    /// The pane the last split added, the way it was split, and when: it slides in.
    pub(in crate::ui::group) appeared: Option<(EntityId, Axis, Instant)>,
    /// Subscriptions to the panes, dropped with their pane.
    pub(in crate::ui::group) subscriptions: Vec<(EntityId, Subscription)>,
}
