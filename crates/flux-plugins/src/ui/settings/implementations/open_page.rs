use gpui::{AnyWindowHandle, App, Context, WeakEntity, Window};

use crate::ui::settings::PluginSettingsPage;

thread_local! {
    /// The page drawn last, and its window: the record actions reach it without the keyboard.
    pub(in crate::ui::settings) static OPEN_PAGE: std::cell::RefCell<Option<(WeakEntity<PluginSettingsPage>, AnyWindowHandle)>> =
        const { std::cell::RefCell::new(None) };
}

pub(in crate::ui::settings) fn with_open_page(
    cx: &mut App,
    f: impl FnOnce(&mut PluginSettingsPage, &mut Window, &mut Context<PluginSettingsPage>) + 'static,
) {
    // The action runs while its window is being updated: the page's window is reached once that
    // update is over.
    cx.defer(move |cx| {
        let Some((page, handle)) = OPEN_PAGE.with(|open| open.borrow().clone()) else {
            return;
        };
        let Some(page) = page.upgrade() else {
            return;
        };
        handle
            .update(cx, |_, window, cx| {
                page.update(cx, |page, cx| f(page, window, cx))
            })
            .ok();
    });
}
