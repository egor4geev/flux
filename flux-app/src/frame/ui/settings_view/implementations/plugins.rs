//! Settings → Plugins: the plugin manager; under it, a page of every plugin that is on and has settings.

use gpui::prelude::*;
use gpui::{App, Context, SharedString, Window};

use crate::base::icons::{self, IconName};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::implementations::pages::view_as;
use crate::frame::ui::settings_view::{Badge, Body, Page, PageIcon, SettingsView};
use crate::i18n::tr;
use crate::plugins::PluginStatus;
use crate::plugins::catalog;
use crate::plugins::manager::{PluginManager, PluginManagerEvent, manager_extras, manager_params};
use crate::plugins::settings::{PluginSettingsPage, plugin_params};

/// The manager: made once, then kept with its search and selection.
pub(super) fn page() -> Page {
    let body = Body::View {
        make: |view, _, window, cx| {
            let plugins = view.plugins.clone();
            let manager = cx.new(|cx| PluginManager::new(plugins, window, cx));
            cx.subscribe_in(&manager, window, |this, _, event, window, cx| match event {
                PluginManagerEvent::OpenSettings(id) => {
                    this.select(Section::Plugin(id.clone()), window, cx)
                }
            })
            .detach();
            manager.into()
        },
        shown: |_, _, _| {},
    };
    let icon = PageIcon::Named(IconName::Puzzle);
    Page::new(
        Section::Plugins,
        Group::Extensions,
        tr("Plugins"),
        icon,
        body,
    )
    .whole()
    .params(|_, _, cx| manager_params(cx))
    .extras(|view, _, cx| manager_extras(&view.plugins, cx))
    .badge(|cx| match catalog::update_count(cx) {
        0 => None,
        count => Some(Badge::Count(count)),
    })
    .opened(|view, _, window, cx| view.manager_opened(window, cx))
}

/// The pages of the plugins that are on and have settings in the manifest.
pub(super) fn plugin_pages(view: &SettingsView, cx: &App) -> Vec<Page> {
    // For the number of updates beside «Plugins» in the sidebar.
    catalog::count_in(&view.plugins);
    let body = Body::View {
        make: |view, section, _, cx| {
            let id = match section {
                Section::Plugin(id) => id.clone(),
                _ => SharedString::default(),
            };
            let (plugins, scroll) = (view.plugins.clone(), view.page_scroll(section));
            cx.new(|cx| PluginSettingsPage::new(id, plugins, scroll, cx))
                .into()
        },
        // Its blocks are out of sight with it (API 0.5).
        shown: |view, shown, cx| {
            if let Some(page) = view_as::<PluginSettingsPage>(view) {
                page.update(cx, |page, cx| page.set_in_sight(shown, cx));
            }
        },
    };
    view.plugins
        .read(cx)
        .plugins()
        .iter()
        .filter(|plugin| plugin.entry.manifest.has_settings_page())
        .filter(|plugin| {
            !matches!(
                plugin.status,
                PluginStatus::Disabled | PluginStatus::Unavailable(_)
            )
        })
        .map(|plugin| {
            let id = SharedString::from(plugin.id().to_string());
            let manifest = &plugin.entry.manifest;
            let icon = match manifest.icon.as_deref() {
                Some(file) => PageIcon::File(icons::plugin_asset(&id, file)),
                None => PageIcon::Named(IconName::Puzzle),
            };
            let name = plugin.tr(&manifest.name).to_string();
            // The manifest's description says what the plugin is (a client of a service says whose
            // API it works through — FluxGram must, by Telegram's terms).
            let lead = plugin.tr(manifest.description.trim()).to_string();
            Page::new(Section::Plugin(id), Group::Extensions, name, icon, body)
                .parent(Section::Plugins)
                .lead(lead)
                .params(|view, section, cx| match section {
                    Section::Plugin(id) => plugin_params(id, &view.plugins, cx),
                    _ => Vec::new(),
                })
        })
        .collect()
}

impl SettingsView {
    /// The manager is opened: at the plugin asked for, with the focus in its search field, as
    /// JetBrains IDEs do.
    fn manager_opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let manager = self
            .views
            .get(&Section::Plugins)
            .and_then(view_as::<PluginManager>);
        let Some(manager) = manager else {
            return;
        };
        if let Some(id) = self.target.take() {
            manager.update(cx, |manager, cx| manager.reveal(id, cx));
        }
        // The window's modal layer focuses Settings once they are made: the search takes the focus
        // after that.
        let manager = manager.downgrade();
        window.defer(cx, move |window, cx| {
            manager
                .update(cx, |manager, cx| manager.focus_search(window, cx))
                .ok();
        });
    }
}
