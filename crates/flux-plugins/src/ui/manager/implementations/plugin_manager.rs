use std::rc::Rc;

use flux_plugin::catalog::IndexEntry;
use gpui::prelude::*;
use gpui::{
    App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, MouseButton,
    MouseDownEvent, Render, SharedString, UniformListScrollHandle, Window, div, px,
};

use crate::PluginStore;
use crate::api::PluginManagerEvent;
use crate::base::components as ui;
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{self, IconName};
use crate::base::input::{InputEvent, TextInput};
use crate::base::params::{Extra, place};
use crate::base::theme::{self, Theme};
use crate::catalog::{self, PluginCatalog};
use crate::i18n::tr;
use crate::model::manager::{
    MENU, Page, Place, Shown, Tab, extras, is_essential, listed, next_index, place_of, shown,
};
#[cfg(feature = "scenario")]
use crate::services::manager::{sample_log, scenario_install_path, scenario_options};
#[cfg(feature = "scenario")]
use crate::ui::manager::run_install;
use crate::ui::manager::{PluginManager, SelectNext, SelectPrevious};

/// What the search of Settings finds on the page: its menu, the catalog, the installed plugins.
pub fn manager_extras(plugins: &Entity<PluginStore>, cx: &App) -> Vec<Extra> {
    extras(shown(plugins.read(cx).plugins()))
}

impl EventEmitter<PluginManagerEvent> for PluginManager {}

impl Focusable for PluginManager {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl PluginManager {
    pub fn new(plugins: Entity<PluginStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search =
            cx.new(|cx| TextInput::new(tr("Search the installed"), cx).icon(IconName::Search));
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

            page: Page::Installed,
            segments: Rc::default(),
            catalog: None,
            search,
            selected: None,
            opened: false,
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

        let catalog = cx.new(|cx| PluginCatalog::new(plugins, cx));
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

    /// Goes where a link leads: a plugin (one just installed; the search would hide it, so it is
    /// cleared), a category of the catalog ("catalog:themes"), a place of the page.
    pub fn reveal(&mut self, target: SharedString, cx: &mut Context<Self>) {
        let installed = self.plugins.read(cx).plugin(&target).is_some();
        let (category, id) = match place_of(&target, installed) {
            Place::Installed(id) => {
                self.page = Page::Installed;
                self.search.update(cx, |search, cx| search.set_text("", cx));
                self.select(id, cx);
                self.opened = true;
                return cx.notify();
            }
            Place::List => {
                self.page = Page::Installed;
                self.opened = false;
                return cx.notify();
            }
            Place::Category(category) => (category, None),
            Place::Offered(id) => (None, Some(id)),
        };
        self.page = Page::Marketplace;
        self.catalog(cx)
            .update(cx, |catalog, cx| catalog.reveal(category, id, cx));
        cx.notify();
    }

    /// The Plugins page was opened: typing goes to the search.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (self.page, &self.catalog) {
            (Page::Marketplace, Some(catalog)) => catalog.read(cx).focus_search(window, cx),
            _ => window.focus(&self.search.focus_handle(cx)),
        }
    }

    /// The catalog's newer versions of the installed plugins, by id.
    pub(super) fn updates(&self, cx: &App) -> Vec<IndexEntry> {
        let Some(index) = catalog::peek(cx) else {
            return Vec::new();
        };
        catalog::updates(self.plugins.read(cx), &index)
    }

    /// The catalog's newer version of a plugin, if any.
    pub(super) fn update_of(&self, id: &str, cx: &App) -> Option<IndexEntry> {
        self.updates(cx).into_iter().find(|entry| entry.id == id)
    }

    /// Updates every plugin the catalog has a newer version of.
    pub(super) fn update_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for entry in self.updates(cx) {
            catalog::install(entry, self.plugins.downgrade(), window, cx);
        }
    }

    /// The plugins of the store, in the order of the list (groups, then the store's order).
    pub(super) fn shown(&self, cx: &App) -> Vec<Shown> {
        let store = self.plugins.read(cx);
        shown(store.plugins())
    }

    pub(super) fn query(&self, cx: &App) -> String {
        self.search.read(cx).text()
    }

    /// The plugins the list shows: those the search finds.
    pub(super) fn listed(&self, cx: &App) -> Vec<Shown> {
        let query = self.query(cx);
        listed(self.shown(cx), query)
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
        let next = next_index(&listed, self.selected.as_ref(), step);
        self.select(listed[next].id.clone(), cx);
    }

    pub(super) fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            self.log_lines.clear();
            cx.notify();
        }
    }

    pub(super) fn set_enabled(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        if !enabled && is_essential(id) {
            return;
        }
        self.plugins
            .update(cx, |store, cx| store.set_enabled(id, enabled, cx));
        cx.notify();
    }

    /// The scenario's start (the `scenario` feature): `FLUX_SCENARIO_PLUGIN=<id>` selects a
    /// plugin, `FLUX_SCENARIO_PLUGIN_TAB=permissions|contributions|log` a tab,
    /// `FLUX_SCENARIO_INSTALL_PATH` starts installing that path.
    #[cfg(feature = "scenario")]
    fn scenario_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let [id, page, tab] = scenario_options();
        if let Ok(id) = id {
            self.selected = Some(id.into());
            self.opened = true;
            self.page = Page::Installed;
        }
        match page.as_deref() {
            Ok("installed") => self.page = Page::Installed,
            Ok("marketplace") => self.page = Page::Marketplace,
            _ => {}
        }
        if let Ok(tab) = tab {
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
                sample_log(&plugin);
            }
        }
        if scenario_install_path().is_some() {
            self.page = Page::Installed;
            let manager = cx.weak_entity();
            let store = self.plugins.downgrade();
            window.defer(cx, move |window, cx| {
                run_install(store, Some(manager), window, cx)
            });
        }
    }
}

impl PluginManager {
    /// The page's name, the installed plugins or the catalog, and the menu.
    fn header(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let updates = self.updates(cx).len();
        let pages = [Page::Installed, Page::Marketplace];
        let active = pages.iter().position(|page| *page == self.page);
        let parts = pages.into_iter().enumerate().map(|(index, page)| {
            let on = active == Some(index);
            let color = if on { ui.foreground } else { ui.text_muted };
            div()
                .id(("plugins-page", index))
                .relative()
                .h(px(24.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .whitespace_nowrap()
                .text_size(px(12.5))
                .text_color(color)
                .when(!on, |part| {
                    part.hover(move |style| style.text_color(ui.foreground))
                })
                .on_click(cx.listener(move |this, _, window, cx| this.set_page(page, window, cx)))
                .child(self.segments.measure(index))
                .child(page.label())
                .when(page == Page::Installed && updates > 0, |part| {
                    part.child(count(updates, ui))
                })
        });
        let switch = div()
            .relative()
            .flex_none()
            .flex()
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(ui::RADIUS_SM + 2.))
            .bg(ui.pressed)
            .child(self.segments.measure_origin())
            .children(self.segments.raised_pill(active, "plugins-pill", ui))
            .children(parts);
        let menu = ui::toggle_button("plugins-menu", IconName::More, self.menu.is_some(), ui)
            .tooltip(ui::tooltip(tr("Install and Reload"), None))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(event.position, window, cx)
                }),
            );
        div()
            .flex_none()
            .pl(px(24.))
            .pr(px(16.))
            .pt(px(16.))
            .pb(px(12.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_XL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Plugins")),
            )
            .child(switch)
            .child(div().relative().flex_none().child(place(MENU)).child(menu))
    }
}

/// How many updates there are, beside a name.
fn count(updates: usize, ui: crate::base::theme::UiColors) -> Div {
    div()
        .min_w(px(17.))
        .h(px(17.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.))
        .bg(ui.pressed)
        .text_size(px(theme::TEXT_XS))
        .child(updates.to_string())
}

impl Render for PluginManager {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.page {
            Page::Marketplace => self.catalog(cx).into_any_element(),
            Page::Installed => self.installed(window, cx).into_any_element(),
        };
        div()
            .key_context("PluginManager")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(
                cx.listener(|this, _: &crate::InstallFromDisk, window, cx| {
                    this.install(window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &crate::ReloadDevPlugins, _, cx| this.reload_dev(cx)))
            .size_full()
            .flex()
            .flex_col()
            .child(self.header(cx))
            .child(body)
            .child(ContextMenu::slot(
                "plugins-menu-slot",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}
