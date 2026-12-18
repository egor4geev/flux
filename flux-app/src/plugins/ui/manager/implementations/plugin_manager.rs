use std::ops::Range;

use flux_plugin::catalog::IndexEntry;
#[cfg(feature = "scenario")]
use flux_plugin::log::Level;
use flux_plugin::registry::{PluginSource, ScanError};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, Div, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, MouseButton, MouseDownEvent, Pixels, Point, Render, ScrollStrategy,
    SharedString, UniformListScrollHandle, WeakEntity, Window, div, px, uniform_list,
};

use crate::app::feedback;
use crate::base::context_menu::ContextMenu;
use crate::base::dialog::Dialog;
use crate::base::icons::{self, IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, settings};
use crate::i18n::{tr, trf, trn};
use crate::plugins::api::PluginManagerEvent;
use crate::plugins::catalog::{self, PluginCatalog};
use crate::plugins::ui::manager::{
    ContributionNames, OpenMenu, Page, PluginManager, SelectNext, SelectPrevious, Shown, Tab,
    broken_row, code_text, contribution_row, contribution_section, contribution_sections,
    contributions_list, dot_separated, facts_view, group_label, is_essential, log_line,
    permissions_view, plugin_icon, run_install, status_line, translated, unavailable_reason,
};
use crate::plugins::{self, PluginStatus, PluginStore};
use crate::workspace::Workspace;

/// The list of plugins; the details take the rest of the page.
const LIST_WIDTH: f32 = 248.;

/// The plugin's icon in the list, and in the details.
const LIST_ICON: f32 = 18.;

const DETAILS_ICON: f32 = 30.;

/// The tabs of the details, as the tool window tabs of JetBrains IDEs.
const TABS_HEIGHT: f32 = 34.;

/// The groups of the list, in its order: what the author works on first.
const GROUPS: [PluginSource; 3] = [
    PluginSource::Dev,
    PluginSource::Installed,
    PluginSource::Bundled,
];

impl EventEmitter<PluginManagerEvent> for PluginManager {}

impl Focusable for PluginManager {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl PluginManager {
    pub fn new(
        plugins: Entity<PluginStore>,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| TextInput::new(tr("Search installed plugins"), cx).icon(IconName::Search));
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, _: &InputEvent, cx| {
                this.keep_selection_listed(cx);
                cx.notify()
            }),
            cx.observe(&plugins, |this, _, cx| {
                this.plugins_changed(cx);
                cx.notify()
            }),
            // Updates offered on the Installed tab follow the catalog.
            cx.observe_global::<catalog::Catalog>(|_, cx| cx.notify()),
        ];
        let mut manager = Self {
            plugins,
            workspace,
            page: Page::Marketplace,
            catalog: None,
            search,
            selected: None,
            tab: Tab::Overview,
            log_lines: Vec::new(),
            log_scroll: UniformListScrollHandle::new(),
            menu: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        manager.plugins_changed(cx);
        // The catalog is read for the updates of the Installed tab too.
        catalog::index(cx);
        catalog::ensure_fresh(cx);
        #[cfg(feature = "scenario")]
        manager.scenario_start(window, cx);
        #[cfg(not(feature = "scenario"))]
        let _ = window;
        if manager.page == Page::Marketplace {
            manager.catalog(cx);
        }
        manager
    }

    /// The Marketplace: made once, then kept with its search and selection.
    fn catalog(&mut self, cx: &mut Context<Self>) -> Entity<PluginCatalog> {
        if let Some(catalog) = &self.catalog {
            return catalog.clone();
        }
        let plugins = self.plugins.clone();
        let workspace = self.workspace.clone();
        let catalog = cx.new(|cx| PluginCatalog::new(plugins, workspace, cx));
        self.catalog = Some(catalog.clone());
        catalog
    }

    /// Shows a tab of the page; the focus goes to its search, as JetBrains IDEs do.
    pub fn set_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            if page == Page::Marketplace {
                self.catalog(cx);
            }
            cx.notify();
        }
        self.focus_search(window, cx);
    }

    /// Shows a plugin on the right.
    pub fn select(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if self.selected.as_ref() != Some(&id) {
            self.selected = Some(id);
            self.log_lines.clear();
            cx.notify();
        }
    }

    /// Shows a plugin even if the search would hide it (one just installed): the search is
    /// cleared.
    pub fn reveal(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.page = Page::Installed;
        if !self.search.read(cx).is_empty() {
            self.search.update(cx, |search, cx| search.set_text("", cx));
        }
        self.select(id, cx);
    }

    /// The Plugins page was opened: typing goes to the search.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (self.page, &self.catalog) {
            (Page::Marketplace, Some(catalog)) => catalog.read(cx).focus_search(window, cx),
            _ => window.focus(&self.search.focus_handle(cx)),
        }
    }

    /// The catalog's newer versions of the installed plugins, by id.
    fn updates(&self, cx: &App) -> Vec<IndexEntry> {
        let Some(index) = catalog::peek(cx) else {
            return Vec::new();
        };
        catalog::updates(self.plugins.read(cx), &index)
    }

    /// The catalog's newer version of a plugin, if any.
    fn update_of(&self, id: &str, cx: &App) -> Option<IndexEntry> {
        self.updates(cx).into_iter().find(|entry| entry.id == id)
    }

    /// Updates every plugin the catalog has a newer version of.
    fn update_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for entry in self.updates(cx) {
            catalog::install(entry, self.workspace.clone(), window, cx);
        }
    }

    /// The plugins of the store, in the order of the list (groups, then the store's order).
    fn shown(&self, cx: &App) -> Vec<Shown> {
        let store = self.plugins.read(cx);
        let mut shown: Vec<Shown> = store
            .plugins()
            .iter()
            .map(|plugin| Shown {
                id: plugin.id().to_string().into(),
                entry: plugin.entry.clone(),
                status: plugin.status.clone(),
                log: plugin.log.clone(),
            })
            .collect();
        shown.sort_by_key(|plugin| {
            GROUPS
                .iter()
                .position(|group| *group == plugin.entry.source)
                .unwrap_or(GROUPS.len())
        });
        shown
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).text()
    }

    /// The plugins the list shows: those the search finds.
    fn listed(&self, cx: &App) -> Vec<Shown> {
        let query = self.query(cx);
        self.shown(cx)
            .into_iter()
            .filter(|plugin| plugin.matches(&query))
            .collect()
    }

    /// The store changed: icons for the new plugins, and a selection that still exists.
    fn plugins_changed(&mut self, cx: &mut Context<Self>) {
        for plugin in self.shown(cx) {
            if plugin.manifest().icon.is_some() {
                icons::register_plugin_files(&plugin.id, plugin.entry.files.clone());
            }
        }
        self.keep_selection_listed(cx);
    }

    /// The selection follows the list: a plugin that went away or that the search hides gives
    /// way to the first one listed.
    fn keep_selection_listed(&mut self, cx: &mut Context<Self>) {
        let listed = self.listed(cx);
        let kept = self
            .selected
            .as_ref()
            .is_some_and(|id| listed.iter().any(|plugin| &plugin.id == id));
        if !kept {
            self.selected = listed.first().map(|plugin| plugin.id.clone());
            self.log_lines.clear();
        }
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        match (self.page, &self.catalog) {
            (Page::Marketplace, Some(catalog)) => {
                catalog.update(cx, |catalog, cx| catalog.select_next(1, cx))
            }
            _ => self.move_selection(1, cx),
        }
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        match (self.page, &self.catalog) {
            (Page::Marketplace, Some(catalog)) => {
                catalog.update(cx, |catalog, cx| catalog.select_next(-1, cx))
            }
            _ => self.move_selection(-1, cx),
        }
    }

    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let listed = self.listed(cx);
        if listed.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|id| listed.iter().position(|plugin| &plugin.id == id));
        let next = match current {
            Some(index) => (index as isize + step).clamp(0, listed.len() as isize - 1) as usize,
            None => 0,
        };
        self.select(listed[next].id.clone(), cx);
    }

    fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            self.log_lines.clear();
            cx.notify();
        }
    }

    fn set_enabled(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        if !enabled && is_essential(id) {
            return;
        }
        self.plugins
            .update(cx, |store, cx| store.set_enabled(id, enabled, cx));
        cx.notify();
    }

    /// «Install Plugin from Disk…» of the gear menu (or the palette while the page has the
    /// focus): the installed plugin gets selected here.
    fn install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        run_install(self.workspace.clone(), Some(cx.weak_entity()), window, cx);
    }

    /// «Reload Development Plugins»: every plugin under development is rebuilt and reloaded.
    fn reload_dev(&mut self, cx: &mut Context<Self>) {
        let dev: Vec<SharedString> = self
            .shown(cx)
            .into_iter()
            .filter(|plugin| plugin.entry.source == PluginSource::Dev && plugin.on())
            .map(|plugin| plugin.id)
            .collect();
        self.plugins.update(cx, |store, cx| {
            for id in &dev {
                store.reload(id, cx);
            }
        });
    }

    /// Asks, then removes an installed plugin or unlinks one under development.
    fn uninstall(&mut self, plugin: &Shown, window: &mut Window, cx: &mut Context<Self>) {
        let name = plugin.name();
        let message = match plugin.entry.source {
            PluginSource::Dev => {
                tr("Flux stops using the plugin's folder; the folder itself stays on disk.")
            }
            _ => tr("The plugin is deleted; its data and settings stay, in case it comes back."),
        };
        let answer = Dialog::warning(trf("Uninstall “{0}”?", &[&name]))
            .message(message)
            .danger(tr("Uninstall"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        let id = plugin.id.clone();
        let plugins = self.plugins.clone();
        cx.spawn_in(window, async move |_, cx| {
            if answer.await != Some(0) {
                return;
            }
            let result = plugins.update(cx, |store, cx| store.uninstall(&id, cx));
            if let Ok(Err(reason)) = result {
                Dialog::warning(trf("Couldn't uninstall “{0}”", &[&name]))
                    .message(reason)
                    .primary(tr("OK"))
                    .show_async(cx)
                    .await;
            }
        })
        .detach();
    }

    /// What stopped the plugin, in full: the error and its details (the backtrace, the build
    /// output).
    fn show_stop_details(&mut self, plugin: &Shown, window: &mut Window, cx: &mut Context<Self>) {
        let PluginStatus::Stopped { error, details } = &plugin.status else {
            return;
        };
        let mut dialog = Dialog::warning(trf("“{0}” stopped", &[&plugin.name()]))
            .message(error.clone())
            .primary(tr("OK"));
        if !details.is_empty() {
            dialog = dialog.details(details.clone());
        }
        // The answer doesn't matter: the dialog only tells.
        drop(dialog.show(window, cx));
    }

    fn open_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        // The items' actions are dispatched where the focus was: here, so the page handles them.
        window.focus(&self.focus_handle);
        let has_dev = self
            .shown(cx)
            .iter()
            .any(|plugin| plugin.entry.source == PluginSource::Dev);
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(tr("Install Plugin from Disk…"), plugins::InstallFromDisk)
                .entry(
                    tr("Check for Updates"),
                    crate::plugins::updates::CheckForUpdates,
                )
                .separator()
                .entry_if(
                    has_dev,
                    tr("Reload Development Plugins"),
                    plugins::ReloadDevPlugins,
                )
        });
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(OpenMenu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    /// The scenario's start (the `scenario` feature): `FLUX_SCENARIO_PLUGIN=<id>` selects a
    /// plugin, `FLUX_SCENARIO_PLUGIN_TAB=permissions|contributions|log` a tab,
    /// `FLUX_SCENARIO_INSTALL_PATH` starts installing that path.
    #[cfg(feature = "scenario")]
    fn scenario_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Ok(id) = std::env::var("FLUX_SCENARIO_PLUGIN") {
            self.selected = Some(id.into());
            self.page = Page::Installed;
        }
        match std::env::var("FLUX_SCENARIO_PLUGINS_PAGE").as_deref() {
            Ok("installed") => self.page = Page::Installed,
            Ok("marketplace") => self.page = Page::Marketplace,
            _ => {}
        }
        if let Ok(tab) = std::env::var("FLUX_SCENARIO_PLUGIN_TAB") {
            self.tab = match tab.as_str() {
                "permissions" => Tab::Permissions,
                "contributions" => Tab::Contributions,
                "log" => Tab::Log,
                _ => Tab::Overview,
            };
            // A log to look at: sample lines of every level.
            if self.tab == Tab::Log
                && let Some(plugin) = self
                    .selected
                    .as_ref()
                    .and_then(|id| self.shown(cx).into_iter().find(|p| &p.id == id))
            {
                for index in 0..40 {
                    let level = [Level::Info, Level::Debug, Level::Warn, Level::Info][index % 4];
                    plugin
                        .log
                        .write(level, &format!("line {index}: scanned 12 files"));
                }
                plugin.log.write(
                    Level::Error,
                    "panicked at src/lib.rs:42: index out of bounds",
                );
            }
        }
        if std::env::var_os("FLUX_SCENARIO_INSTALL_PATH").is_some() {
            self.page = Page::Installed;
            let manager = cx.weak_entity();
            let workspace = self.workspace.clone();
            window.defer(cx, move |window, cx| {
                run_install(workspace, Some(manager), window, cx)
            });
        }
    }
}

// --- Drawing ---

impl PluginManager {
    /// The page's title, a line about plugins, the tabs, and the gear menu.
    fn render_header(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let menu_open = self.menu.is_some();
        let updates = self.updates(cx).len();
        let tabs = [Page::Marketplace, Page::Installed].map(|page| {
            let active = self.page == page;
            div()
                .id(SharedString::from(format!("plugins-page-{page:?}")))
                .h(px(26.))
                .px_3()
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .font_weight(FontWeight::MEDIUM)
                .when(active, |tab| tab.bg(ui.pressed).text_color(ui.foreground))
                .when(!active, |tab| {
                    tab.text_color(ui.text_muted)
                        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.set_page(page, window, cx)
                }))
                .child(page.label())
                .when(page == Page::Installed && updates > 0, |tab| {
                    tab.child(ui::badge(updates.to_string(), ui.accent_text))
                })
        });
        div()
            .flex_none()
            .px_4()
            .pt_4()
            .pb_3()
            .flex()
            .items_start()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(theme::TEXT_LG))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Plugins")),
                    )
                    .child(div().text_color(ui.text_muted).child(tr(
                        "Plugins add commands, tool windows and settings. Each runs in its own sandbox: a plugin can't crash Flux, and it reaches only what its permissions allow.",
                    ))),
            )
            .child(
                div()
                    .flex_none()
                    .p_0p5()
                    .flex()
                    .gap_0p5()
                    .rounded(px(ui::RADIUS_MD))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.island_border)
                    .children(tabs),
            )
            .child(
                ui::toggle_button("plugins-gear", IconName::Settings, menu_open, ui)
                    .tooltip(ui::tooltip(tr("Install and Reload"), None))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_menu(event.position, window, cx)
                        }),
                    ),
            )
    }

    /// The list: the search field, the updates, then the groups of plugins; at the bottom, whether
    /// Flux looks for updates when it starts.
    fn render_list(&self, listed: &[Shown], any: bool, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let mut rows: Vec<AnyElement> = Vec::new();
        let updates = self.updates(cx).len();
        if updates > 0 {
            rows.push(
                div()
                    .mx_1()
                    .mb_1()
                    .px_2()
                    .py_1p5()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(ui::RADIUS_SM))
                    .bg(UiColors::tint(ui.accent, 0.10))
                    .child(icon(IconName::Download, ui.accent_text).size(px(13.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.foreground)
                            .child(trn(updates, "{n} update", "{n} updates")),
                    )
                    .child(
                        div()
                            .id("plugins-update-all")
                            .flex_none()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.accent_text)
                            .cursor_pointer()
                            .hover(|style| style.underline())
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.update_all(window, cx)
                            }))
                            .child(tr("Update All")),
                    )
                    .into_any_element(),
            );
        }
        for group in GROUPS {
            let members: Vec<&Shown> = listed
                .iter()
                .filter(|plugin| plugin.entry.source == group)
                .collect();
            if members.is_empty() {
                continue;
            }
            rows.push(
                div()
                    .px_2()
                    .pt_2()
                    .pb_1()
                    .child(ui::section_label(group_label(group), ui))
                    .into_any_element(),
            );
            for plugin in members {
                rows.push(self.render_row(plugin, cx).into_any_element());
            }
        }
        // Folders whose manifest can't be read: listed, so that a plugin under development with a
        // mistake in its manifest doesn't just vanish.
        let broken: Vec<ScanError> = self.plugins.read(cx).scan_errors().to_vec();
        if !broken.is_empty() && self.search.read(cx).is_empty() {
            rows.push(
                div()
                    .px_2()
                    .pt_2()
                    .pb_1()
                    .child(ui::section_label(tr("Couldn't Load"), ui))
                    .into_any_element(),
            );
            for (index, error) in broken.into_iter().enumerate() {
                rows.push(broken_row(index, error, ui).into_any_element());
            }
        }
        let body = if rows.is_empty() {
            let (title, hint) = if any {
                (
                    tr("No plugins found").to_string(),
                    tr("Search looks in names, descriptions and authors.").to_string(),
                )
            } else {
                (
                    tr("No plugins yet").to_string(),
                    tr("Install one from a folder or an archive: the gear menu above.").to_string(),
                )
            };
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .px_4()
                .text_center()
                .child(icon(IconName::Puzzle, ui.dim).size(px(24.)))
                .child(div().text_color(ui.text_muted).child(title))
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(hint),
                )
                .into_any_element()
        } else {
            div()
                .id("plugin-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px_1()
                .pb_1()
                .flex()
                .flex_col()
                .gap_0p5()
                .children(rows)
                .into_any_element()
        };
        let check = settings::check_plugin_updates(cx);
        let footer = div()
            .flex_none()
            .px_2p5()
            .py_2()
            .flex()
            .items_center()
            .gap_2()
            .border_t_1()
            .border_color(ui.divider)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("Check for updates at start")),
            )
            .child(
                ui::switch("plugins-check-updates", check, ui).on_click(cx.listener(
                    move |_, _: &ClickEvent, _, cx| {
                        settings::set_check_plugin_updates(!check, cx);
                        cx.notify()
                    },
                )),
            );
        div()
            .flex_none()
            .w(px(LIST_WIDTH))
            .h_full()
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .child(div().flex_none().p_2().child(self.search.clone()))
            .child(body)
            .child(footer)
    }

    /// A plugin in the list: its icon, name and version, what it's doing, and its switch.
    fn render_row(&self, plugin: &Shown, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let selected = self.selected.as_ref() == Some(&plugin.id);
        let on = plugin.on();
        let available = plugin.available();
        let (mut status, mut status_color) = status_line(plugin, ui);
        if let Some(update) = self.update_of(&plugin.id, cx)
            && catalog::progress(&plugin.id, cx).is_none()
        {
            status = trf("Update available: {0}", &[&update.version]).into();
            status_color = ui.accent_text;
        }
        if let Some(progress) = catalog::progress(&plugin.id, cx) {
            status = progress.label().into();
            status_color = ui.accent_text;
        }
        let essential = is_essential(&plugin.id);
        let id = plugin.id.clone();
        let switch_id = plugin.id.clone();
        div()
            .id(SharedString::from(format!("plugin-row-{}", plugin.id)))
            .flex()
            .items_center()
            .gap_2p5()
            .px_2()
            .py_1p5()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.select(id.clone(), cx)))
            .child(plugin_icon(
                plugin,
                LIST_ICON,
                if on { ui.text_muted } else { ui.dim },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_1p5()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if on { ui.foreground } else { ui.text_muted })
                                    .child(plugin.name()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .child(plugin.manifest().version.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(status_color)
                            .truncate()
                            .child(status),
                    ),
            )
            .when(!essential, |row| {
                // Unavailable: dimmed, no hover; the change fades.
                row.child(
                    ui::available(
                        ui::switch(
                            SharedString::from(format!("plugin-switch-{}", plugin.id)),
                            on,
                            ui,
                        ),
                        available,
                    )
                    .when(available, |switch| {
                        switch.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.set_enabled(&switch_id, !on, cx)
                        }))
                    }),
                )
            })
    }

    /// The selected plugin: who it is, its buttons, the tabs.
    fn render_details(&mut self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let manifest = plugin.manifest().clone();
        // Where it comes from (a badge: a word for one plugin, unlike the list's group labels); a
        // downloaded plugin needs none.
        let source = match plugin.entry.source {
            PluginSource::Bundled if is_essential(&plugin.id) => {
                Some((tr("Part of Flux"), ui.text_muted))
            }
            PluginSource::Bundled => Some((tr("Built-in"), ui.text_muted)),
            PluginSource::Installed => None,
            PluginSource::Dev => Some((tr("Development"), ui.amber)),
        };
        let mut meta: Vec<AnyElement> = Vec::new();
        if !manifest.authors.is_empty() {
            meta.push(
                div()
                    .min_w_0()
                    .truncate()
                    .child(manifest.authors.join(", "))
                    .into_any_element(),
            );
        }
        if let Some(repository) = manifest.repository.clone() {
            let shown = repository
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .to_string();
            meta.push(
                div()
                    .id("plugin-repository")
                    .min_w_0()
                    .truncate()
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(move |_, _, cx| cx.open_url(&repository))
                    .child(shown)
                    .into_any_element(),
            );
        }
        let identity = div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .size(px(DETAILS_ICON + 14.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ui::RADIUS_MD))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.island_border)
                    .child(plugin_icon(
                        plugin,
                        DETAILS_ICON - 8.,
                        if plugin.on() { ui.accent_text } else { ui.dim },
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(plugin.name()),
                            )
                            .child(ui::badge(manifest.version.clone(), ui.text_muted))
                            .children(source.map(|(label, color)| ui::badge(label, color))),
                    )
                    .when(!meta.is_empty(), |column| {
                        column.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .children(dot_separated(meta, ui)),
                        )
                    }),
            );
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .child(
                div()
                    .flex_none()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(identity)
                    .child(self.render_buttons(plugin, cx))
                    .children(self.render_status_banner(plugin, cx)),
            )
            .child(self.render_tabs(cx))
            .child(ui::divider(ui))
            .child(self.render_tab(plugin, cx))
    }

    /// The plugin's buttons: on / off, restart, reload, settings, uninstall.
    fn render_buttons(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let on = plugin.on();
        let mut buttons: Vec<AnyElement> = Vec::new();
        // The catalog's newer version: Update first, as JetBrains IDEs put it.
        match (
            catalog::progress(&plugin.id, cx),
            self.update_of(&plugin.id, cx),
        ) {
            (Some(progress), _) => {
                buttons.push(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.accent_text)
                        .child(progress.label())
                        .into_any_element(),
                );
                if !progress.installing() {
                    let id = plugin.id.clone();
                    buttons.push(
                        ui::text_button("plugin-update-cancel", tr("Cancel"), false, ui)
                            .on_click(move |_, _, cx| catalog::cancel(&id, cx))
                            .into_any_element(),
                    );
                }
            }
            (None, Some(update)) => {
                let label = trf("Update to {0}", &[&update.version]);
                buttons.push(
                    ui::primary_button("plugin-update", label, true, ui)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            catalog::install(update.clone(), this.workspace.clone(), window, cx)
                        }))
                        .into_any_element(),
                );
            }
            (None, None) => {}
        }
        if plugin.available() && !is_essential(&plugin.id) {
            let id = plugin.id.clone();
            let button = if on {
                ui::text_button("plugin-disable", tr("Disable"), false, ui)
            } else {
                ui::primary_button("plugin-enable", tr("Enable"), true, ui)
            };
            buttons.push(
                button
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_enabled(&id, !on, cx)
                    }))
                    .into_any_element(),
            );
        }
        if matches!(plugin.status, PluginStatus::Stopped { .. }) {
            let id = plugin.id.clone();
            buttons.push(
                ui::text_button("plugin-restart", tr("Restart"), false, ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.plugins.update(cx, |store, cx| store.restart(&id, cx))
                    }))
                    .into_any_element(),
            );
        }
        if plugin.entry.source == PluginSource::Dev && on {
            let id = plugin.id.clone();
            buttons.push(
                ui::text_button("plugin-reload", tr("Reload"), false, ui)
                    .tooltip(ui::tooltip(
                        tr("Builds the plugin with cargo and loads it again"),
                        None,
                    ))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.plugins.update(cx, |store, cx| store.reload(&id, cx))
                    }))
                    .into_any_element(),
            );
        }
        if on && plugin.manifest().has_settings_page() {
            let id = plugin.id.clone();
            buttons.push(
                ui::text_button("plugin-settings", tr("Settings"), false, ui)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.emit(PluginManagerEvent::OpenSettings(id.clone()))
                    }))
                    .into_any_element(),
            );
        }
        if plugin.entry.source != PluginSource::Bundled {
            let shown = plugin.clone();
            buttons.push(div().flex_1().into_any_element());
            buttons.push(
                ui::text_button("plugin-uninstall", tr("Uninstall"), true, ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.uninstall(&shown, window, cx)
                    }))
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1p5()
            .children(buttons)
    }

    /// Why the plugin isn't running, when it's not: stopped by itself, or unavailable.
    fn render_status_banner(&self, plugin: &Shown, cx: &mut Context<Self>) -> Option<Div> {
        let ui = Theme::ui(cx);
        let (color, icon_name, text, details) = match &plugin.status {
            PluginStatus::Stopped { error, details } => (
                ui.error,
                IconName::Error,
                trf("Stopped: {0}", &[error]),
                !details.is_empty(),
            ),
            PluginStatus::Unavailable(reason) => (
                ui.warning,
                IconName::Warning,
                unavailable_reason(&plugin.entry, reason),
                false,
            ),
            _ => return None,
        };
        let shown = plugin.clone();
        Some(
            div()
                .flex()
                .items_start()
                .gap_2()
                .px_2p5()
                .py_2()
                .rounded(px(ui::RADIUS_SM))
                .bg(UiColors::tint(color, 0.10))
                .border_1()
                .border_color(UiColors::tint(color, 0.30))
                .child(div().pt(px(2.)).child(icon(icon_name, color).size(px(13.))))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.foreground)
                        .child(text),
                )
                .when(details, |banner| {
                    banner.child(
                        div()
                            .id("plugin-stop-details")
                            .flex_none()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.accent_text)
                            .cursor_pointer()
                            .hover(|style| style.underline())
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.show_stop_details(&shown, window, cx)
                            }))
                            .child(tr("Details")),
                    )
                }),
        )
    }

    /// The tabs: Overview, Permissions, Contributions, Log.
    fn render_tabs(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let tabs = Tab::ALL.into_iter().map(|tab| {
            let active = self.tab == tab;
            let group = SharedString::from(format!("plugin-tab-{tab:?}"));
            div()
                .id(group.clone())
                .group(group.clone())
                .relative()
                .h_full()
                .flex()
                .items_center()
                .cursor_pointer()
                .child(
                    // An id: the label's color fades under the pointer.
                    ui::section_label(tab.label(), ui)
                        .id("label")
                        .when(active, |label| label.text_color(ui.foreground))
                        .when(!active, |label| {
                            label.group_hover(group.clone(), move |style| {
                                style.text_color(ui.text_muted)
                            })
                        }),
                )
                // The active tab is underlined with the accent.
                .when(active, |tab| {
                    tab.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(px(6.))
                            .h(px(2.))
                            .rounded(px(1.))
                            .bg(ui.accent),
                    )
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.set_tab(tab, cx)))
        });
        div()
            .flex_none()
            .h(px(TABS_HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .gap_4()
            .children(tabs)
    }

    fn render_tab(&mut self, plugin: &Shown, cx: &mut Context<Self>) -> AnyElement {
        match self.tab {
            Tab::Log => self.render_log(plugin, cx).into_any_element(),
            tab => {
                let content = match tab {
                    Tab::Overview => self.render_overview(plugin, cx),
                    Tab::Permissions => self.render_permissions(plugin, cx),
                    _ => self.render_contributions(plugin, cx),
                };
                div()
                    .id("plugin-tab-content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_3()
                    .child(content)
                    .into_any_element()
            }
        }
    }

    /// The description (Markdown), then the facts: the id, the API, the folder.
    fn render_overview(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let manifest = plugin.manifest();
        let description = translated(&plugin.entry, &manifest.description);
        let text = if description.trim().is_empty() {
            div()
                .text_color(ui.dim)
                .child(tr("The plugin has no description."))
                .into_any_element()
        } else {
            crate::base::markdown::render(
                &crate::base::markdown::parse(description),
                ui.foreground,
                Theme::get(cx),
            )
        };
        let mut facts: Vec<(&'static str, AnyElement)> = vec![
            (tr("Identifier"), code_text(manifest.id.clone(), ui)),
            (tr("Plugin API"), code_text(manifest.api.clone(), ui)),
        ];
        if let Some(dir) = plugin.entry.files.dir() {
            let path = dir.to_path_buf();
            facts.push((
                tr("Folder"),
                div()
                    .id("plugin-folder")
                    .min_w_0()
                    .truncate()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .tooltip(ui::tooltip(tr("Show in Finder"), None))
                    .on_click(move |_, _, cx| cx.reveal_path(&path))
                    .child(flux_platform::paths::tilde(dir))
                    .into_any_element(),
            ));
        }
        // Where its problems go (part 10.6): Flux's, the catalog's or the plugin's own tracker.
        let report = feedback::PluginReport {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            repository: manifest.repository.clone(),
            bundled: plugin.entry.source == PluginSource::Bundled,
        };
        if let Some(link) = feedback::report_issue_link("plugin-report-issue", report, ui) {
            facts.push((tr("Feedback"), link));
        }
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(text)
            .child(ui::divider(ui))
            .child(facts_view(facts, ui))
    }

    /// What the plugin may do beyond the API, in plain words, and what the sandbox keeps from it.
    fn render_permissions(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        permissions_view(plugin.manifest(), Theme::ui(cx))
    }
}

impl PluginManager {
    /// What the plugin adds to the window: commands, tool windows, status bar items, languages,
    /// language servers, themes, icon sets, settings; what of them couldn't be read.
    fn render_contributions(&self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let manifest = plugin.manifest();
        let entry = plugin.entry.clone();
        let names = ContributionNames {
            themes: crate::base::theme::available(cx)
                .into_iter()
                .filter(|theme| {
                    theme
                        .plugin
                        .as_ref()
                        .is_some_and(|owner| owner.as_ref() == plugin.id.as_ref())
                })
                .map(|theme| {
                    let appearance = match theme.appearance {
                        crate::base::theme::Appearance::Light => "light",
                        crate::base::theme::Appearance::Dark => "dark",
                    };
                    (theme.name.to_string(), appearance.to_string())
                })
                .collect(),
            icon_themes: crate::base::icon_themes::available()
                .into_iter()
                .filter(|icons| icons.plugin == plugin.id)
                .map(|icons| icons.name.to_string())
                .collect(),
            problems: crate::base::contributions::problems(&plugin.id, cx),
        };
        let default_agent = crate::base::agent_registry::default_agent_name(cx);
        let translate = move |text: &str| {
            crate::agents::actions::substitute_agent_name(
                translated(&entry, text),
                default_agent.as_deref(),
            )
        };
        let mut sections = contribution_sections(manifest, &translate, names, ui);
        if !manifest.settings.is_empty() {
            let count = manifest.settings.len();
            let id = plugin.id.clone();
            let open = plugin.on().then(|| {
                div()
                    .id("plugin-open-settings")
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.accent_text)
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.emit(PluginManagerEvent::OpenSettings(id.clone()))
                    }))
                    .child(tr("Open"))
            });
            sections.push(contribution_section(
                tr("Settings"),
                std::iter::once(
                    contribution_row(
                        IconName::Settings,
                        trn(count, "{n} setting", "{n} settings"),
                        None,
                        ui,
                    )
                    .children(open),
                ),
                ui,
            ));
        }
        contributions_list(sections, ui)
    }

    /// The plugin's log: the newest line at the bottom, followed as lines come.
    fn render_log(&mut self, plugin: &Shown, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let lines = plugin.log.lines();
        if lines.len() != self.log_lines.len() && !lines.is_empty() {
            self.log_scroll
                .scroll_to_item(lines.len() - 1, ScrollStrategy::Bottom);
        }
        self.log_lines = lines;
        let count = self.log_lines.len();
        let path = plugin.log.path();
        let log = plugin.log.clone();
        let toolbar = div()
            .flex_none()
            .px_3()
            .py_2()
            .flex()
            .items_center()
            .gap_1p5()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(trn(count, "{n} line", "{n} lines")),
            )
            .child(
                ui::text_button("plugin-log-clear", tr("Clear"), false, ui).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        log.clear();
                        this.log_lines.clear();
                        cx.notify()
                    },
                )),
            )
            .children(path.filter(|path| path.exists()).map(|path| {
                ui::text_button("plugin-log-reveal", tr("Show in Finder"), false, ui)
                    .on_click(move |_, _, cx| cx.reveal_path(&path))
            }));
        let body = if count == 0 {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(ui.dim)
                .child(tr("Nothing in the log yet"))
                .into_any_element()
        } else {
            uniform_list(
                "plugin-log",
                count,
                cx.processor(|this, range: Range<usize>, _, cx| {
                    let ui = Theme::ui(cx);
                    range
                        .filter_map(|index| this.log_lines.get(index))
                        .map(|line| log_line(line, ui))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(self.log_scroll.clone())
            .flex_1()
            .px_3()
            .pb_2()
            .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(body)
    }
}

impl Render for PluginManager {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.page {
            Page::Marketplace => self.catalog(cx).into_any_element(),
            Page::Installed => self.render_installed(cx).into_any_element(),
        };
        div()
            .key_context("PluginManager")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(
                cx.listener(|this, _: &plugins::InstallFromDisk, window, cx| {
                    this.install(window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &plugins::ReloadDevPlugins, _, cx| this.reload_dev(cx)),
            )
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_header(cx))
            .child(body)
            .child(ContextMenu::slot(
                "plugins-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

impl PluginManager {
    /// The Installed tab: the list and the selected plugin.
    fn render_installed(&mut self, cx: &mut Context<Self>) -> Div {
        let any = !self.plugins.read(cx).plugins().is_empty();
        let listed = self.listed(cx);
        let selected = self
            .selected
            .as_ref()
            .and_then(|id| listed.iter().find(|plugin| &plugin.id == id))
            .cloned();
        let details = match selected {
            Some(plugin) => self.render_details(&plugin, cx).into_any_element(),
            None => {
                let ui = Theme::ui(cx);
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .text_color(ui.dim)
                    .child(tr("Select a plugin to see its details"))
                    .into_any_element()
            }
        };
        div()
            .flex_1()
            .min_h_0()
            .px_4()
            .pb_4()
            .flex()
            .gap_3()
            .child(self.render_list(&listed, any, cx))
            .child(details)
    }
}
