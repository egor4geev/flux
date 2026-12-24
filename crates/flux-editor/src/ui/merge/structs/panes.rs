use gpui::{Entity, Point};

use crate::Editor;
use crate::model::merge::{LineSpans, MergeModel, Pane, Spot};
use crate::ui::merge::Flash;

/// The three panes and what is known about them.
pub(in crate::ui::merge) struct Panes {
    pub(in crate::ui::merge) model: MergeModel,
    pub(in crate::ui::merge) left: Entity<Editor>,
    pub(in crate::ui::merge) result: Entity<Editor>,
    pub(in crate::ui::merge) right: Entity<Editor>,
    /// Changed words of each conflict on each side, by block index.
    pub(in crate::ui::merge) words: Vec<(LineSpans, LineSpans)>,
    /// The file's lines end with `\r\n`: the result is written with them.
    pub(in crate::ui::merge) crlf: bool,
    /// The pane that scrolled last leads the others.
    pub(in crate::ui::merge) driver: Pane,
    /// The scroll offsets of the panes as of the last frame.
    pub(in crate::ui::merge) synced: Option<[Point<f32>; 3]>,
    /// The current block, or where the caret went from it: F7 goes on from there.
    pub(in crate::ui::merge) spot: Spot,
    /// The carets as of the last frame: the one that moved says where the user is.
    pub(in crate::ui::merge) carets: [usize; 3],
    /// The first row of each block and how many rows it takes, as of the last frame.
    pub(in crate::ui::merge) rows: Vec<(usize, usize)>,
    /// What the sides are: the word, and the branch or the commit beside it.
    pub(in crate::ui::merge) captions: [(&'static str, String); 2],
    /// Blocks just decided, gliding to their new colors.
    pub(in crate::ui::merge) flashes: Vec<Flash>,
}
