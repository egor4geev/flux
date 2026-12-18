use std::collections::HashMap;

use flux_git::FileStatus;
use gpui::{Entity, FocusHandle, Subscription};

use crate::git::GitStore;
use crate::git::ui::push::PushRepo;

pub struct PushDialog {
    pub(in crate::git::ui::push) git: Entity<GitStore>,
    pub(in crate::git::ui::push) focus_handle: FocusHandle,
    pub(in crate::git::ui::push) repos: Vec<PushRepo>,
    /// The selected commit: index in `repos`, index in its commits.
    pub(in crate::git::ui::push) selected: Option<(usize, usize)>,
    /// Files of commits, by hash, read when a commit is selected.
    pub(in crate::git::ui::push) files: HashMap<String, Vec<(FileStatus, String)>>,
    pub(in crate::git::ui::push) tags: bool,
    pub(in crate::git::ui::push) _subscriptions: Vec<Subscription>,
}
