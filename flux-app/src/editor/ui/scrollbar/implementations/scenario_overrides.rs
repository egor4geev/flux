//! What scenarios set for the scrollbar.

use gpui::{App, Bounds, Entity, Pixels};

use crate::editor::Editor;
use crate::editor::model::scrollbar::PixelMark;
use crate::editor::services::scrollbar::scenario_setting;
use crate::editor::ui::scrollbar::hover_at;

// --- Scenarios ---

/// `FLUX_SCENARIO_SCROLLBAR=hover:<fraction>`: the mouse is taken to be over the lane at that
/// fraction of its height (a scenario can't move the mouse): the tooltip of the marks there shows.
#[cfg(feature = "scenario")]
pub(in crate::editor::ui::scrollbar) fn scenario_hover(
    editor: &Entity<Editor>,
    marks: &[PixelMark],
    lane: Bounds<Pixels>,
    cx: &mut App,
) {
    let Some(fraction) = scenario_setting().and_then(|setting| {
        setting
            .split(',')
            .find_map(|part| part.strip_prefix("hover:")?.parse::<f32>().ok())
    }) else {
        return;
    };
    let y = f32::from(lane.top()) + f32::from(lane.size.height) * fraction;
    let hover = hover_at(editor, marks, lane.left(), y, cx);
    // Every frame: the marks change as the language server publishes.
    if editor.read(cx).scrollbar.hover != hover {
        editor.update(cx, |editor, cx| {
            editor.scrollbar.over_v = hover.is_some();
            editor.scrollbar.hover = hover;
            cx.notify();
        });
    }
}
