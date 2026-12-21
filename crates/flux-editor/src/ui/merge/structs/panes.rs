use gpui::{Entity, Point};

use crate::Editor;
use crate::model::merge::{LineSpans, MergeModel, Pane};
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
    /// The captions of the sides.
    pub(in crate::ui::merge) captions: (String, String),
    /// Blocks just decided, gliding to their new colors.
    pub(in crate::ui::merge) flashes: Vec<Flash>,
}
