use std::rc::Rc;

use flux_git::CommitInfo;
use gpui::{Entity, FocusHandle, Subscription, UniformListScrollHandle};

use crate::GitStore;
use crate::commit_details::CommitDetailsView;
use crate::ui::changed_files::ChangedFiles;
use crate::ui::compare::{CommitRow, Loading, Menu, Tab};
use crate::ui::diff_pane::DiffPane;
use flux_base::components::Segments;

pub struct CompareDialog {
    pub(in crate::ui::compare) git: Entity<GitStore>,
    pub(in crate::ui::compare) repo: usize,
    /// The older side: the branch, tag or revision the comparison was asked for.
    pub(in crate::ui::compare) left: String,
    /// The newer side: the current branch (`HEAD` when detached) or another one; `None` — the
    /// working copy.
    pub(in crate::ui::compare) right: Option<String>,
    pub(in crate::ui::compare) tab: Tab,
    /// In the left and not in the right; in the right and not in the left.
    pub(in crate::ui::compare) commits: Loading<(Vec<CommitInfo>, Vec<CommitInfo>)>,
    pub(in crate::ui::compare) rows: Vec<CommitRow>,
    pub(in crate::ui::compare) selected: Option<usize>,
    /// The files are in `files`; here, how reading them went.
    pub(in crate::ui::compare) files_read: Loading<()>,
    pub(in crate::ui::compare) details: Entity<CommitDetailsView>,
    pub(in crate::ui::compare) files: Entity<ChangedFiles>,
    pub(in crate::ui::compare) diff: Entity<DiffPane>,
    /// Counts the readings: one of sides chosen before is dropped.
    pub(in crate::ui::compare) generation: usize,
    pub(in crate::ui::compare) scroll: UniformListScrollHandle,
    pub(in crate::ui::compare) segments: Rc<Segments>,
    pub(in crate::ui::compare) menu: Option<Menu>,
    pub(in crate::ui::compare) focus_handle: FocusHandle,
    pub(in crate::ui::compare) _subscriptions: Vec<Subscription>,
}
