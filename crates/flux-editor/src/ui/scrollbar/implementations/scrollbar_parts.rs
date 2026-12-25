//! The scrollbar of an editor: its lane, its kind, drawing it.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, IntoElement, Pixels, Window, div, px};

use crate::Editor;
use crate::model::scrollbar::Kind;
use crate::ui::scrollbar::{ScrollbarElement, block_marks, marks_tooltip, problems_widget};

pub fn init(_cx: &mut App) {}

/// The lane at the right edge of an editor: the text and its soft wraps end before it.
pub const LANE_WIDTH: f32 = 14.;

/// The width the scrollbar takes at the right edge of the text area: the text and its soft wraps
/// end before it.
pub fn lane_width(editor: &Editor) -> Pixels {
    if editor.no_scrollbar {
        return px(0.);
    }
    match kind(editor) {
        Kind::Document => px(LANE_WIDTH),
        Kind::Field => px(0.),
    }
}

pub(in crate::ui::scrollbar) fn kind(editor: &Editor) -> Kind {
    match editor.message {
        Some(_) => Kind::Field,
        None => Kind::Document,
    }
}

/// The scrollbar, its marks, the problems widget and the marks' tooltip, over the editor's text
/// area (an absolutely positioned child of it).
pub fn render(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Option<AnyElement> {
    if editor.no_scrollbar {
        return None;
    }
    // A host's decorations (the diff viewer's blocks) are the element's for this one frame: the text
    // takes them before the lane is laid out.
    let blocks = editor
        .frame_decorations
        .as_deref()
        .map(|decorations| Rc::new(block_marks(decorations, editor.document.text())));
    let lane = ScrollbarElement {
        editor: cx.entity(),
        blocks,
    };
    let widget = match editor.is_hosted() {
        true => Vec::new(),
        false => problems_widget(editor, window, cx),
    };
    let tooltip = marks_tooltip(editor, window, cx);
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(lane)
            .children(widget)
            .children(tooltip)
            .into_any_element(),
    )
}
