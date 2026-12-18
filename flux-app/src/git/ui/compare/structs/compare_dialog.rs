use std::collections::HashMap;

use flux_git::CommitInfo;
use gpui::{Entity, FocusHandle, UniformListScrollHandle};

use crate::git::GitStore;
use crate::git::ui::compare::{Changed, CommitRow, Loading, Tab};

pub struct CompareDialog {
    pub(in crate::git::ui::compare) git: Entity<GitStore>,
    pub(in crate::git::ui::compare) repo: usize,
    /// The branch (or tag, revision) the user chose.
    pub(in crate::git::ui::compare) target: String,
    /// What it is compared with: the current branch (its name, or `HEAD` when detached) and its
    /// label; `None` — the working tree.
    pub(in crate::git::ui::compare) current: Option<(String, String)>,
    pub(in crate::git::ui::compare) tab: Tab,
    /// In the target and not in the current branch; in the current branch and not in the target.
    pub(in crate::git::ui::compare) commits: Loading<(Vec<CommitInfo>, Vec<CommitInfo>)>,
    pub(in crate::git::ui::compare) rows: Vec<CommitRow>,
    pub(in crate::git::ui::compare) selected_commit: Option<usize>,
    /// The commit list or the selected commit's files has the keyboard.
    pub(in crate::git::ui::compare) in_commit_files: bool,
    pub(in crate::git::ui::compare) commit_files: HashMap<String, Loading<Vec<Changed>>>,
    pub(in crate::git::ui::compare) selected_commit_file: usize,
    pub(in crate::git::ui::compare) files: Loading<Vec<Changed>>,
    pub(in crate::git::ui::compare) selected_file: usize,
    pub(in crate::git::ui::compare) commit_scroll: UniformListScrollHandle,
    pub(in crate::git::ui::compare) file_scroll: UniformListScrollHandle,
    pub(in crate::git::ui::compare) focus_handle: FocusHandle,
}
