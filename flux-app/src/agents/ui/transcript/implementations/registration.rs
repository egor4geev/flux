use gpui::App;

use crate::base::selection;

pub fn init(cx: &mut App) {
    crate::agents::agent_view::init(cx);
    // After the subagent view's keys: Esc clears a selection before it goes back.
    selection::init(cx);
}
