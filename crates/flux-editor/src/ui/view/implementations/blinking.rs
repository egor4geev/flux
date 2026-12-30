//! The blinking of the cursor.

use std::time::Duration;

use gpui::{Context, Task, Window};

use crate::Editor;
use flux_base::theme;

impl Editor {
    /// Called when focus or window activity changes: the cursor is shown immediately, and the blink
    /// timer exists only while the editor is focused and the window is active.
    pub(in crate::ui::view) fn restart_blink(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let blinking = self.focus_handle.is_focused(window) && window.is_window_active();
        self.cursor_visible = true;
        self.blink_task = theme::CURSOR_BLINK
            .filter(|_| blinking)
            .map(|period| Self::blink(period, cx));
        cx.notify();
    }

    /// An edit or movement: the cursor is shown immediately, and the next blink comes after a full
    /// period. That is why the cursor doesn't blink while typing.
    pub(in crate::ui::view) fn pause_blink(&mut self, cx: &mut Context<Self>) {
        self.cursor_visible = true;
        if self.blink_task.is_some()
            && let Some(period) = theme::CURSOR_BLINK
        {
            self.blink_task = Some(Self::blink(period, cx));
        }
    }

    fn blink(period: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(period).await;
                let toggled = this.update(cx, |this, cx| {
                    this.cursor_visible = !this.cursor_visible;
                    cx.notify();
                });
                if toggled.is_err() {
                    break;
                }
            }
        })
    }
}
