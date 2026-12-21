use std::collections::HashMap;

use flux_git::CommitInfo;
use gpui::{Entity, FocusHandle, UniformListScrollHandle};

use crate::GitStore;
use crate::ui::compare::{Changed, CommitRow, Loading, Tab};

pub struct CompareDialog {
    pub(in crate::ui::compare) git: Entity<GitStore>,
    pub(in crate::ui::compare) repo: usize,
    /// The branch (or tag, revision) the user chose.
    pub(in crate::ui::compare) target: String,
    /// What it is compared with: the current branch (its name, or `HEAD` when detached) and its
    /// label; `None` — the working tree.
    pub(in crate::ui::compare) current: Option<(String, String)>,
    pub(in crate::ui::compare) tab: Tab,
    /// In the target and not in the current branch; in the current branch and not in the target.
    pub(in crate::ui::compare) commits: Loading<(Vec<CommitInfo>, Vec<CommitInfo>)>,
    pub(in crate::ui::compare) rows: Vec<CommitRow>,
    pub(in crate::ui::compare) selected_commit: Option<usize>,
    /// The commit list or the selected commit's files has the keyboard.
    pub(in crate::ui::compare) in_commit_files: bool,
    pub(in crate::ui::compare) commit_files: HashMap<String, Loading<Vec<Changed>>>,
    pub(in crate::ui::compare) selected_commit_file: usize,
    pub(in crate::ui::compare) files: Loading<Vec<Changed>>,
    pub(in crate::ui::compare) selected_file: usize,
    pub(in crate::ui::compare) commit_scroll: UniformListScrollHandle,
    pub(in crate::ui::compare) file_scroll: UniformListScrollHandle,
    pub(in crate::ui::compare) focus_handle: FocusHandle,
}
