use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use gpui::{Entity, FocusHandle, Point, Subscription, Task};

use crate::Editor;
use crate::model::diff::{Base, Compare, DiffModel, Reverted, Side, Unified};
use crate::repository::GitStore;
use crate::ui::diff::Proposal;

/// The diff of one file: HEAD ↔ working copy.
pub struct DiffView {
    pub(in crate::ui::diff) path: PathBuf,
    /// The path as the git hub knows it (canonical): the key of the commit checkboxes.
    pub(in crate::ui::diff) key: PathBuf,
    pub(in crate::ui::diff) git: Entity<GitStore>,
    pub(in crate::ui::diff) base: Base,
    /// The file isn't in HEAD (new, untracked): the HEAD side shows a note instead of text.
    pub(in crate::ui::diff) new_file: bool,
    /// The HEAD side; made once the HEAD version is read.
    pub(in crate::ui::diff) base_editor: Option<Entity<Editor>>,
    /// The working copy; `None` — the file is deleted.
    pub(in crate::ui::diff) working: Option<Entity<Editor>>,
    /// The working copy has NUL bytes: it isn't compared.
    pub(in crate::ui::diff) binary: bool,
    /// The viewer opened the working copy's editor and the file has no tab of its own: closing the
    /// viewer asks to save its changes.
    pub(in crate::ui::diff) owns_working: bool,
    pub(in crate::ui::diff) model: Option<Rc<DiffModel>>,
    /// A diff runs in the background; `stale` — the texts changed meanwhile, run again after it.
    pub(in crate::ui::diff) computing: Option<Task<()>>,
    pub(in crate::ui::diff) stale: bool,
    pub(in crate::ui::diff) unified: bool,
    /// The unified text's editor, and the model it was built from.
    pub(in crate::ui::diff) unified_editor: Option<Entity<Editor>>,
    pub(in crate::ui::diff) unified_text: Option<(Rc<DiffModel>, Rc<Unified>)>,
    /// The side that scrolled last leads the other one.
    pub(in crate::ui::diff) driver: Side,
    /// The scroll offsets of both sides as of the last frame: the one that moved alone leads.
    pub(in crate::ui::diff) synced: Option<(Point<f32>, Point<f32>)>,
    /// A block just reverted, fading out.
    pub(in crate::ui::diff) reverted: Option<Reverted>,
    /// When side by side ↔ unified last switched: the new body fades in ([`motion::FADE`]).
    ///
    /// [`motion::FADE`]: flux_base::motion::FADE
    pub(in crate::ui::diff) switched: Option<Instant>,
    /// A comparison of two revisions (or a revision and the working copy) instead of HEAD and the
    /// working copy.
    pub(in crate::ui::diff) compare: Option<Compare>,
    /// An edit Claude or a plugin proposes instead of HEAD and the working copy.
    pub(in crate::ui::diff) proposal: Option<Proposal>,
    pub(in crate::ui::diff) focus_handle: FocusHandle,
    pub(in crate::ui::diff) _subscriptions: Vec<Subscription>,
}
