use gpui::{AnyWindowHandle, App, Context, WeakEntity, Window};
use serde_json::Value;

use crate::base::settings;
use crate::plugins::PluginStore;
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

/// `settings.set` (API 0.3): a plugin writes one of its settings — checked against the manifest
/// by `flux-plugin`; none brings back the default. An open page shows it at once (it observes the
/// store); the plugin isn't told `settings-changed` about its own write.
pub(crate) fn set_from_plugin(
    store: &mut PluginStore,
    plugin: &str,
    key: &str,
    value: Option<Value>,
    cx: &mut Context<PluginStore>,
) {
    let _ = store;
    settings::set_plugin_value(plugin, key, value, cx);
    cx.notify();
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
