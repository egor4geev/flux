use std::rc::Rc;
use std::sync::Arc;

use flux_git::Hunk;
use gpui::{Pixels, Task, WeakEntity};

use crate::repository::GitStore;
use crate::ui::git_gutter::{ChangePopup, PopupMotion};

/// The editor's git state.
#[derive(Default)]
pub struct GitState {
    /// The window's git hub, once the editor is registered with it.
    pub store: Option<WeakEntity<GitStore>>,
    /// The HEAD version, without `\r` before `\n`; `None` — no markers (not in a repository, a new
    /// file, binary, too large).
    pub base: Option<Arc<str>>,
    /// Changed blocks of the text against the base, in order. While a computation is pending, the
    /// previous ones shifted by the edits.
    pub hunks: Vec<Hunk>,
    /// Bumped by every change of the text or the base: a result computed for an older one is
    /// dropped.
    pub(in crate::ui::git_gutter) version: u64,
    /// The hunks were computed for the current text.
    pub(in crate::ui::git_gutter) fresh: bool,
    /// Where the gutter started in the last frame: the markers are at its left edge.
    pub(crate) gutter_left: Pixels,
    pub(in crate::ui::git_gutter) task: Option<Task<()>>,
    pub(in crate::ui::git_gutter) popup: Option<Rc<ChangePopup>>,
    /// The popup closing, and moving to another change.
    pub(in crate::ui::git_gutter) popup_motion: PopupMotion<Rc<ChangePopup>>,
}
