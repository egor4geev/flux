//! Waking the view once a flash's tint has held.

use gpui::Context;

use crate::editor::ui::merge::{FLASH_HOLD, MergeView};

/// Draws the merge tool again once the tint of a decision's lines starts to fade: nothing asks for
/// frames while it holds.
pub(in crate::editor::ui::merge) fn wake_after_hold(cx: &mut Context<MergeView>) {
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(FLASH_HOLD).await;
        this.update(cx, |_, cx| cx.notify()).ok();
    })
    .detach();
}
