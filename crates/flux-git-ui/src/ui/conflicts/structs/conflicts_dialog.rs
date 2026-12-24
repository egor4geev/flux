use std::collections::HashMap;
use std::path::PathBuf;

use flux_git::RepoState;
use gpui::{App, Entity, FocusHandle, SharedString, Subscription, Window};

use crate::GitStore;
use crate::model::conflicts::Row;

/// Opens the merge tool for one conflicted file.
pub(in crate::ui::conflicts) type OnMerge = Box<dyn Fn(usize, PathBuf, &mut Window, &mut App)>;

/// Opens the commit window to conclude a merge once all conflicts are resolved.
pub(in crate::ui::conflicts) type OnCommit = Box<dyn Fn(&mut Window, &mut App)>;

pub struct ConflictsDialog {
    pub(in crate::ui::conflicts) git: Entity<GitStore>,
    pub(in crate::ui::conflicts) on_merge: OnMerge,
    pub(in crate::ui::conflicts) on_commit: OnCommit,
    pub(in crate::ui::conflicts) focus_handle: FocusHandle,
    pub(in crate::ui::conflicts) rows: Vec<Row>,
    /// The selected files (absolute paths), and the one the arrows move from.
    pub(in crate::ui::conflicts) selected: Vec<PathBuf>,
    pub(in crate::ui::conflicts) cursor: Option<PathBuf>,
    /// Where a ⇧-click or ⇧-arrow range starts.
    pub(in crate::ui::conflicts) anchor: Option<PathBuf>,
    /// The files read so far, and whether each is binary: the merge tool takes texts.
    pub(in crate::ui::conflicts) binary: HashMap<PathBuf, bool>,
    /// "Resolved: palette.rs": what has just left the list.
    pub(in crate::ui::conflicts) resolved: Option<SharedString>,
    /// The operation whose conflicts are resolved here: with none left, the dialog says how to go on.
    pub(in crate::ui::conflicts) operation: Option<(usize, RepoState)>,
    /// Accept is running: the buttons wait.
    pub(in crate::ui::conflicts) busy: bool,
    pub(in crate::ui::conflicts) _subscription: Subscription,
}
