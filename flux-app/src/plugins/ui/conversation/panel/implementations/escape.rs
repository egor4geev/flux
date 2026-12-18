use gpui::{Context, Window};

use crate::plugins::ui::conversation::view::{CancelEdit, Conversation};

/// Esc in the field closes the open panel first (the field's own Esc leaves an edit).
pub(in crate::plugins::ui::conversation) fn field_escape(
    this: &mut Conversation,
    _: &CancelEdit,
    window: &mut Window,
    cx: &mut Context<Conversation>,
) {
    if this.panel.is_open() {
        cx.stop_propagation();
        this.close_panel(window, cx);
    }
}
