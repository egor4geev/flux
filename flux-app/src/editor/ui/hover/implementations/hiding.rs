//! Hiding the popup when the mouse leaves it.

use std::time::Duration;

use gpui::{Context, Window};

use crate::base::popup;
use crate::editor::Editor;
use crate::editor::ui::hover::Trigger;

/// After the mouse leaves the symbol: time to reach the popup.
pub(in crate::editor::ui::hover) const HIDE_DELAY: Duration = Duration::from_millis(300);

pub(in crate::editor::ui::hover) fn schedule_hide(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.hover.hide_task.is_some() {
        return;
    }
    editor.hover.hide_task = Some(cx.spawn(async move |this, cx| {
        cx.background_executor().timer(HIDE_DELAY).await;
        this.update(cx, |editor, cx| {
            let hover = &mut editor.hover;
            hover.hide_task = None;
            let Some(popup) = &hover.popup else {
                return;
            };
            let stays = hover.over_popup
                || hover
                    .mouse_over
                    .is_some_and(|position| popup.range.contains(&position));
            if popup.trigger == Trigger::Mouse && !stays {
                hover.popup = None;
                cx.notify();
            }
        })
        .ok();
    }));
}

/// From the popup's mouse watcher: where the mouse is relative to the popup and the text.
pub(in crate::editor::ui::hover) fn watch_mouse(
    editor: &mut Editor,
    over_popup: bool,
    over_text: bool,
    cx: &mut Context<Editor>,
) {
    let hover = &mut editor.hover;
    hover.over_popup = over_popup;
    if over_text || over_popup {
        return;
    }
    // Out of the editor (another panel, the title bar): no symbol under the mouse anymore.
    hover.mouse_over = None;
    if hover
        .popup
        .as_ref()
        .is_some_and(|popup| popup.trigger == Trigger::Mouse)
    {
        schedule_hide(editor, cx);
    }
}

pub(in crate::editor::ui::hover) fn is_visible(editor: &Editor, window: &Window) -> bool {
    let Some(popup) = &editor.hover.popup else {
        return false;
    };
    (!popup.blocks.is_empty() || !popup.diagnostics.is_empty() || !popup.link_blocks.is_empty())
        && popup.selection == *editor.document.selection()
        && editor.focus_handle.is_focused(window)
        && popup::anchor(editor, popup.range.start).is_some()
}
