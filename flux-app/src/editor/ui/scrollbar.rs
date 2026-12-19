//! The editor's scrollbar (part 10.5), as JetBrains IDEs draw it: a lane at the right edge with
//! marks of the whole document — Git changes in a thin column along its left side, problems across
//! the rest over find results, the caret's line across — a thumb that shows while the editor
//! scrolls or the mouse is over the lane (always, when macOS shows legacy scroll bars), and the
//! problems widget in the editor's top right corner (✖ 1 ⚠ 3 ↑ ↓; a green check when the file is
//! clean).
//!
//! Marks are laid out as IntelliJ lays out its error stripe (`EditorMarkupModelImpl`): the editor's
//! scrollable height — with the room after the last line — onto the lane, never stretched; a mark
//! of one line is 3 px tall. A click on a mark (or near it) puts the caret there, hovering shows what
//! the marks are. A click on the track pages towards it; ⌥-click, or macOS's "Jump to the spot
//! that's clicked", jumps there and keeps dragging. Rows come from the editor's
//! [`WrapMap`](crate::editor::wrap::WrapMap): a soft-wrapped line takes several.
//!
//! A commit message field has no lane: a thin thumb over the text's right edge. Without soft wrap,
//! a thumb at the bottom scrolls sideways when the visible lines are wider than the text area.

/// The enums, one per file.
mod enums {
    pub(super) mod look;
}
/// The structs, one per file.
mod structs {
    pub(super) mod frame;
    pub(super) mod geometry;
    pub(super) mod scrollbar_element;
    pub(super) mod scrollbar_state;
    pub(super) mod widget_state;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod marks;
    pub(super) mod marks_tooltip;
    pub(super) mod mouse;
    pub(super) mod problems_widget;
    #[cfg(feature = "scenario")]
    pub(super) mod scenario_overrides;
    pub(super) mod scrollbar_element;
    pub(super) mod scrollbar_parts;
    pub(super) mod system_scrollers;
    pub(super) mod thumbs;
    pub(super) mod widget_state;
}

pub use implementations::scrollbar_parts::LANE_WIDTH;
pub use implementations::scrollbar_parts::init;
pub use implementations::scrollbar_parts::lane_width;
pub use implementations::scrollbar_parts::render;
pub use structs::scrollbar_state::ScrollbarState;

use enums::look::Look;
use implementations::marks::{
    block_marks, change_marks, line_marks_key, problem_and_match_marks, source_key,
};
use implementations::marks_tooltip::{hover_at, marks_tooltip};
use implementations::mouse::listen;
use implementations::problems_widget::problems_widget;
#[cfg(feature = "scenario")]
use implementations::scenario_overrides::scenario_hover;
use implementations::scrollbar_parts::kind;
use implementations::system_scrollers::{click_jumps, overlay_scrollers};
use implementations::thumbs::{
    BOTTOM_STRIP, BOTTOM_THUMB, FIELD_STRIP, FIELD_THUMB, THUMB_INSET, TRACK_MARGIN, schedule_fade,
};
use structs::frame::Frame;
use structs::geometry::Geometry;
use structs::scrollbar_element::ScrollbarElement;
use structs::widget_state::WidgetState;
