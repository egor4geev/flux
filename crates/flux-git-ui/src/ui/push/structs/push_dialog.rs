use std::collections::HashMap;

use flux_git::{FileStatus, LineCounts};
use gpui::{Entity, FocusHandle, Subscription};

use crate::GitStore;
use crate::ui::push::PushRepo;

pub struct PushDialog {
    pub(in crate::ui::push) git: Entity<GitStore>,
    pub(in crate::ui::push) focus_handle: FocusHandle,
    pub(in crate::ui::push) repos: Vec<PushRepo>,
    /// The selected commit: index in `repos`, index in its commits.
    pub(in crate::ui::push) selected: Option<(usize, usize)>,
    /// Files of commits, by hash, read when a commit is selected.
    pub(in crate::ui::push) files: HashMap<String, Vec<(FileStatus, String)>>,
    /// The lines of those files, read after them.
    pub(in crate::ui::push) counts: HashMap<String, LineCounts>,
    pub(in crate::ui::push) tags: bool,
    pub(in crate::ui::push) _subscriptions: Vec<Subscription>,
}
