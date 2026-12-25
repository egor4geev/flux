use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use gpui::{Entity, EntityId, FocusHandle, Point, Subscription, Task};

use crate::Editor;
use crate::model::diff::{Base, Compare, DiffModel, Reverted, Rows, Side, Unified};
use crate::repository::GitStore;
use crate::ui::diff::{Pictures, Proposal};
use flux_base::components::Segments;

/// The diff of one file: HEAD ↔ working copy.
pub struct DiffView {
    pub(in crate::ui::diff) path: PathBuf,
    /// The path as the git hub knows it (canonical): the key of the commit checkboxes.
    pub(in crate::ui::diff) key: PathBuf,
    pub(in crate::ui::diff) git: Entity<GitStore>,
    pub(in crate::ui::diff) base: Base,
    /// The file isn't in HEAD (new, untracked): there is no text on the left.
    pub(in crate::ui::diff) new_file: bool,
    /// The HEAD side; its text comes with the model that was made from it.
    pub(in crate::ui::diff) base_editor: Option<Entity<Editor>>,
    /// The working copy; `None` — the file is deleted.
    pub(in crate::ui::diff) working: Option<Entity<Editor>>,
    /// The working copy has NUL bytes: it isn't compared.
    pub(in crate::ui::diff) binary: bool,
    /// Both versions of a picture, in place of the texts.
    pub(in crate::ui::diff) pictures: Pictures,
    /// The viewer opened the working copy's editor and the file has no tab of its own: closing the
    /// viewer asks to save its changes.
    pub(in crate::ui::diff) owns_working: bool,
    pub(in crate::ui::diff) model: Option<Rc<DiffModel>>,
    /// A diff runs in the background; `stale` — the texts changed meanwhile, run again after it.
    pub(in crate::ui::diff) computing: Option<Task<()>>,
    pub(in crate::ui::diff) stale: bool,
    pub(in crate::ui::diff) unified: bool,
    /// A small diff in a list ([`Self::show_brief`]): always unified, without the switch and the captions.
    pub(in crate::ui::diff) brief: bool,
    /// The unified text's editor, and the model it was built from.
    pub(in crate::ui::diff) unified_editor: Option<Entity<Editor>>,
    pub(in crate::ui::diff) unified_text: Option<(Rc<DiffModel>, Rc<Unified>)>,
    /// The rows of the last frame.
    pub(in crate::ui::diff) rows: Rc<Rows>,
    /// The lines of the left side that were taken out of the folds, in order.
    pub(in crate::ui::diff) opened: Vec<Range<u32>>,
    /// The block whose numbers stand out: F7 goes on from it, ⌃⌘→ reverts it.
    pub(in crate::ui::diff) current: usize,
    /// The caret as of the last frame: in which editor, and where.
    pub(in crate::ui::diff) caret: Option<(EntityId, usize)>,
    /// The caret was moved here: it says what the current block is, and opens the folds it goes
    /// into. The view opens at its start, wherever the file's caret was.
    pub(in crate::ui::diff) caret_moved: bool,
    /// The line of the right side to put at the top of the next frame: at first, and when side by
    /// side ↔ unified switches.
    pub(in crate::ui::diff) top: Option<u32>,
    /// Its tab came forward before the texts were compared: they take the keyboard once they are
    /// there.
    pub(in crate::ui::diff) forward: bool,
    /// The side that scrolled last leads the other one.
    pub(in crate::ui::diff) driver: Side,
    /// The scroll offsets of both sides as of the last frame: the one that moved alone leads.
    pub(in crate::ui::diff) synced: Option<(Point<f32>, Point<f32>)>,
    /// A block just reverted, fading out.
    pub(in crate::ui::diff) reverted: Option<Reverted>,
    /// The right side was edited here: with no differences left the texts stay in sight, and ⌘Z
    /// works.
    pub(in crate::ui::diff) edited: bool,
    /// When side by side ↔ unified last switched: the new body fades in ([`motion::FADE`]).
    ///
    /// [`motion::FADE`]: flux_base::motion::FADE
    pub(in crate::ui::diff) switched: Option<Instant>,
    /// Side by side | Unified, and the pill that glides between them.
    pub(in crate::ui::diff) looks: Rc<Segments>,
    /// The view is too narrow for the labels in its header.
    pub(in crate::ui::diff) narrow: bool,
    /// A comparison of two revisions (or a revision and the working copy) instead of HEAD and the
    /// working copy.
    pub(in crate::ui::diff) compare: Option<Compare>,
    /// An edit Claude or a plugin proposes instead of HEAD and the working copy.
    pub(in crate::ui::diff) proposal: Option<Proposal>,
    pub(in crate::ui::diff) focus_handle: FocusHandle,
    pub(in crate::ui::diff) _subscriptions: Vec<Subscription>,
}
