use gpui::{Entity, Point};

use crate::editor::Editor;
use crate::editor::model::merge::{LineSpans, MergeModel, Pane};
use crate::editor::ui::merge::Flash;

/// The three panes and what is known about them.
pub(in crate::editor::ui::merge) struct Panes {
    pub(in crate::editor::ui::merge) model: MergeModel,
    pub(in crate::editor::ui::merge) left: Entity<Editor>,
    pub(in crate::editor::ui::merge) result: Entity<Editor>,
    pub(in crate::editor::ui::merge) right: Entity<Editor>,
    /// Changed words of each conflict on each side, by block index.
    pub(in crate::editor::ui::merge) words: Vec<(LineSpans, LineSpans)>,
    /// The file's lines end with `\r\n`: the result is written with them.
    pub(in crate::editor::ui::merge) crlf: bool,
    /// The pane that scrolled last leads the others.
    pub(in crate::editor::ui::merge) driver: Pane,
    /// The scroll offsets of the panes as of the last frame.
    pub(in crate::editor::ui::merge) synced: Option<[Point<f32>; 3]>,
    /// The captions of the sides.
    pub(in crate::editor::ui::merge) captions: (String, String),
    /// Blocks just decided, gliding to their new colors.
    pub(in crate::editor::ui::merge) flashes: Vec<Flash>,
}
