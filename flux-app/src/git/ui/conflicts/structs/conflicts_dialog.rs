use std::path::PathBuf;

use gpui::{App, Entity, FocusHandle, Subscription, Window};

use crate::git::GitStore;
use crate::git::model::conflicts::Row;

/// Opens the merge tool for one conflicted file.
pub(in crate::git::ui::conflicts) type OnMerge = Box<dyn Fn(usize, PathBuf, &mut Window, &mut App)>;

/// Opens the commit window to conclude a merge once all conflicts are resolved.
pub(in crate::git::ui::conflicts) type OnCommit = Box<dyn Fn(&mut Window, &mut App)>;

pub struct ConflictsDialog {
    pub(in crate::git::ui::conflicts) git: Entity<GitStore>,
    pub(in crate::git::ui::conflicts) on_merge: OnMerge,
    pub(in crate::git::ui::conflicts) on_commit: OnCommit,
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
