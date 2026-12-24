use std::path::PathBuf;
use std::time::SystemTime;

use gpui::{Entity, FocusHandle, Subscription};

use crate::repository::GitStore;
use crate::ui::merge::State;

pub struct MergeView {
    pub(in crate::ui::merge) repo: usize,
    pub(in crate::ui::merge) path: PathBuf,
    /// The path as the git hub knows it (canonical).
    pub(in crate::ui::merge) key: PathBuf,
    /// Relative to the repository's working tree.
    pub(in crate::ui::merge) relative: Option<String>,
    pub(in crate::ui::merge) git: Entity<GitStore>,
    pub(in crate::ui::merge) state: State,
    /// When the file was last written, as of the opening: Apply doesn't write over a newer one without a question.
    pub(in crate::ui::merge) written: Option<SystemTime>,
    /// The file was seen conflicted: when it stops being so, the window closes.
    pub(in crate::ui::merge) was_conflicted: bool,
    /// Apply or Accept is running: the watcher leaves the window alone meanwhile.
    pub(in crate::ui::merge) finishing: bool,
    /// A question is open: ⎋ and the ✕ don't ask another one.
    pub(in crate::ui::merge) asking: bool,
    pub(in crate::ui::merge) focus_handle: FocusHandle,
    pub(in crate::ui::merge) _subscriptions: Vec<Subscription>,
}
