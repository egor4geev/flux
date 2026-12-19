use std::time::Instant;

use gpui::{Point, Task};

use crate::editor::model::scrollbar::{Drag, Hover, LaidMarks, LineMarks};
use crate::editor::ui::scrollbar::WidgetState;

/// What the scrollbar of one editor keeps between frames.
#[derive(Default)]
pub struct ScrollbarState {
    /// The scroll offset of the last frame: a change shows the thumbs.
    pub(in crate::editor::ui::scrollbar) last_scroll: Option<Point<f32>>,
    /// When the editor last scrolled up or down, and sideways (or the mouse left the thumb).
    pub(in crate::editor::ui::scrollbar) shown_v: Option<Instant>,
    pub(in crate::editor::ui::scrollbar) shown_h: Option<Instant>,
    /// The mouse is over the lane (a field: the strip at its edge), or over the bottom strip.
    pub(in crate::editor::ui::scrollbar) over_v: bool,
    pub(in crate::editor::ui::scrollbar) over_h: bool,
    /// A thumb being dragged.
    pub(in crate::editor::ui::scrollbar) drag: Option<Drag>,
    /// The marks under the mouse, for the tooltip.
    pub(in crate::editor::ui::scrollbar) hover: Option<Hover>,
    /// The tooltip leaving, and moving to other marks.
    pub(in crate::editor::ui::scrollbar) tooltip_motion:
        crate::editor::git_gutter::PopupMotion<Hover>,
    /// The problems widget's check, and its looks coming and going.
    pub(in crate::editor::ui::scrollbar) widget: WidgetState,
    /// The document's marks by line, while their sources stay the same.
    pub(in crate::editor::ui::scrollbar) marks: Option<LineMarks>,
    /// The marks laid out on the lane, while neither they nor the lane change.
    pub(in crate::editor::ui::scrollbar) laid: Option<LaidMarks>,
    /// When the thumbs are due to fade, and the task that redraws the editor then.
    pub(in crate::editor::ui::scrollbar) hide_due: Option<Instant>,
    pub(in crate::editor::ui::scrollbar) hide_running: bool,
    pub(in crate::editor::ui::scrollbar) hide_task: Option<Task<()>>,
}
