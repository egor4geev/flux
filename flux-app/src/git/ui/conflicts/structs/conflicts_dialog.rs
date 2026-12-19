use std::path::PathBuf;

use gpui::{Entity, FocusHandle, Subscription, WeakEntity};

use crate::git::GitStore;
use crate::git::model::conflicts::Row;
use crate::workspace::Workspace;

pub struct ConflictsDialog {
    pub(in crate::git::ui::conflicts) git: Entity<GitStore>,
    pub(in crate::git::ui::conflicts) workspace: WeakEntity<Workspace>,
    pub(in crate::git::ui::conflicts) focus_handle: FocusHandle,
    pub(in crate::git::ui::conflicts) rows: Vec<Row>,
    /// The selected files (absolute paths), and the one the arrows move from.
    pub(in crate::git::ui::conflicts) selected: Vec<PathBuf>,
    pub(in crate::git::ui::conflicts) cursor: Option<PathBuf>,
    /// Where a ⇧-click or ⇧-arrow range starts.
    pub(in crate::git::ui::conflicts) anchor: Option<PathBuf>,
    /// Accept is running: the buttons wait.
    pub(in crate::git::ui::conflicts) busy: bool,
    pub(in crate::git::ui::conflicts) _subscription: Subscription,
}
