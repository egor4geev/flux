use gpui::{AnyWindowHandle, App, Context, WeakEntity, Window};

use crate::plugins::ui::settings::PluginSettingsPage;

thread_local! {
    /// The page drawn last, and its window: the record actions reach it without the keyboard.
    pub(in crate::plugins::ui::settings) static OPEN_PAGE: std::cell::RefCell<Option<(WeakEntity<PluginSettingsPage>, AnyWindowHandle)>> =
        const { std::cell::RefCell::new(None) };
}

pub(in crate::plugins::ui::settings) fn with_open_page(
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

/// `system.open-settings` (API 0.3): Settings on the plugin's own page.
pub(crate) fn open(
    workspace: &mut crate::workspace::Workspace,
    plugin: &str,
    window: &mut Window,
    cx: &mut Context<crate::workspace::Workspace>,
) {
    let section = crate::frame::settings_view::Section::Plugin(plugin.to_string().into());
    crate::frame::settings_view::open(workspace, section, window, cx);
}
