//! What scenarios set for the scrollbar.

use gpui::{App, Bounds, Entity, Pixels};

use crate::editor::Editor;
use crate::editor::ui::scrollbar::{PixelMark, hover_at};

// --- Scenarios ---

/// `FLUX_SCENARIO_SCROLLBAR=always`: the thumbs always show (as with legacy scroll bars), so shots
/// have them.
#[cfg(feature = "scenario")]
pub(in crate::editor::ui::scrollbar) fn scenario_always() -> bool {
    scenario_setting().is_some_and(|setting| setting.split(',').any(|part| part == "always"))
}

#[cfg(feature = "scenario")]
fn scenario_setting() -> Option<&'static str> {
    static SETTING: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    SETTING
        .get_or_init(|| std::env::var("FLUX_SCENARIO_SCROLLBAR").ok())
        .as_deref()
}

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
