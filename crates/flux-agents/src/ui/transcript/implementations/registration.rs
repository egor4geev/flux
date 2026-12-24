use gpui::App;

use crate::ui::selection;

pub fn init(cx: &mut App) {
    crate::agent_view::init(cx);
    crate::ui::transcript::implementations::typing_keys::init(cx);
    // After the subagent view's keys: Esc clears a selection before it goes back.
    selection::init(cx);
}
