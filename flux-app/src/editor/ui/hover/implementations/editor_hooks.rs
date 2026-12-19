//! What the editor tells the popup: edits, the mouse, the key context.

use std::time::Duration;

use gpui::{Context, KeyContext, MouseMoveEvent, Window};

use crate::editor::Editor;
use crate::editor::model::hover::hover_range;
use crate::editor::ui::hover::{
    Pending, Trigger, is_visible, plugin_link_at, position_under, schedule_hide, show, update_link,
};

/// How long the mouse rests over a symbol before the popup shows.
const HOVER_DELAY: Duration = Duration::from_millis(500);

/// From `Editor::text_changed`: an edit hides everything and cancels the waiting.
pub fn text_changed(editor: &mut Editor) {
    let hover = &mut editor.hover;
    hover.pending = None;
    hover.popup = None;
    hover.hide_task = None;
    hover.link = None;
    hover.plugin_link = None;
    // Gone at once: what was typed is where it stood.
    hover.motion = Default::default();
}

/// From `Editor::on_mouse_move`: a pause over a symbol shows its popup; leaving the symbol of the
/// shown popup hides it after a moment.
pub fn mouse_moved(editor: &mut Editor, event: &MouseMoveEvent, cx: &mut Context<Editor>) {
    // Dragging a selection: no hover.
    let position = match event.pressed_button {
        Some(_) => None,
        None => position_under(editor, event.position),
    };
    editor.hover.mouse_over = position;
    update_link(editor, event.modifiers, cx);
    if let Some(popup) = &editor.hover.popup
        && popup.trigger == Trigger::Mouse
    {
        if position.is_some_and(|p| popup.range.contains(&p)) {
            editor.hover.hide_task = None;
            editor.hover.pending = None;
            return;
        }
        schedule_hide(editor, cx);
    }
    let Some((position, range)) = position.and_then(|p| {
        Some((
            p,
            hover_range(
                editor.document.text(),
                &editor.diagnostics,
                plugin_link_at(editor, p),
                p,
            )?,
        ))
    }) else {
        editor.hover.pending = None;
        return;
    };
    if editor
        .hover
        .pending
        .as_ref()
        .is_some_and(|pending| pending.range == range)
    {
        return;
    }
    let task = cx.spawn({
        let range = range.clone();
        async move |this, cx| {
            cx.background_executor().timer(HOVER_DELAY).await;
            this.update(cx, |editor, cx| {
                editor.hover.pending = None;
                show(editor, position, range, Trigger::Mouse, cx);
            })
            .ok();
        }
    });
    editor.hover.pending = Some(Pending { range, _task: task });
}

/// Adds `showing_hover` to the editor's key context while a popup is shown (Esc hides it).
pub fn extend_key_context(editor: &Editor, window: &Window, context: &mut KeyContext) {
    if is_visible(editor, window) {
        context.add("showing_hover");
    }
}
