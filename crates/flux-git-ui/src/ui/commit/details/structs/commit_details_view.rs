use std::time::Instant;

use gpui::{Entity, FocusHandle, Subscription};

use crate::GitStore;
use crate::model::commit::details::Loaded;
use crate::ui::changed_files::ChangedFiles;
use flux_base::components::Copied;

pub struct CommitDetailsView {
    pub(in crate::ui::commit::details) git: Entity<GitStore>,
    pub(in crate::ui::commit::details) focus_handle: FocusHandle,
    /// Under the editor the files stand first, in a big window the message does.
    pub(in crate::ui::commit::details) files_first: bool,
    /// The repository and the commits shown (newest first).
    pub(in crate::ui::commit::details) shown: Option<(usize, Vec<String>)>,
    /// The selection asked for last, as `shown`: until its details are read, the pane keeps
    /// showing the commits before it.
    pub(in crate::ui::commit::details) requested: Option<(usize, Vec<String>)>,
    /// `Reading` — nothing read to show yet.
    pub(in crate::ui::commit::details) loaded: Loaded,
    /// When what is shown came, and whether it fades in (`flux_base::motion`).
    pub(in crate::ui::commit::details) arrived: Option<(Instant, bool)>,
    /// The branches containing the (single) shown commit, once read.
    pub(in crate::ui::commit::details) branches: Option<Result<Vec<String>, String>>,
    /// "In 3 branches" is open: their chips are shown.
    pub(in crate::ui::commit::details) branches_open: bool,
    pub(in crate::ui::commit::details) copied: Copied,
    /// Answers to an older selection are dropped.
    pub(in crate::ui::commit::details) generation: u64,
    pub(in crate::ui::commit::details) files: Entity<ChangedFiles>,
    pub(in crate::ui::commit::details) _subscriptions: Vec<Subscription>,
}
