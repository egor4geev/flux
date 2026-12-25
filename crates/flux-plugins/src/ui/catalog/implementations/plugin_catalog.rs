use flux_plugin::catalog::{Category, IndexEntry};
use gpui::prelude::*;
use gpui::{App, Context, Entity, FocusHandle, Focusable, Render, SharedString, Window};

use crate::PluginStore;
use crate::base::icons::IconName;
use crate::base::input::{InputEvent, TextInput};
use crate::i18n::tr;
use crate::model::catalog::{
    Catalog, Tab, ensure_fresh, fetch, filtered, index, keep_selection, next_index, peek,
};
#[cfg(feature = "scenario")]
use crate::services::catalog::{scenario_install, scenario_plugin, scenario_tab};
use crate::ui::catalog::{PluginCatalog, install};

impl Focusable for PluginCatalog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl PluginCatalog {
    pub fn new(plugins: Entity<PluginStore>, cx: &mut Context<Self>) -> Self {
        let search =
            cx.new(|cx| TextInput::new(tr("Search the catalog"), cx).icon(IconName::Search));
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, _: &InputEvent, cx| {
                this.keep_selection_listed(cx);
                cx.notify()
            }),
            cx.observe(&plugins, |_, _, cx| cx.notify()),
            cx.observe_global::<Catalog>(|this, cx| {
                this.keep_selection_listed(cx);
                cx.notify()
            }),
        ];
        index(cx);
        ensure_fresh(cx);
        let mut catalog = Self {
            plugins,

            search,
            category: None,
            selected: None,
            opened: false,
            tab: Tab::Overview,
            #[cfg(feature = "scenario")]
            scenario_install: scenario_install(),
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        #[cfg(feature = "scenario")]
        if let Ok(id) = scenario_plugin() {
            catalog.selected = Some(id.into());
            catalog.opened = true;
        }
        #[cfg(feature = "scenario")]
        if let Ok(tab) = scenario_tab() {
            catalog.tab = match tab.as_str() {
                "permissions" => Tab::Permissions,
                "contributions" => Tab::Contributions,
                _ => Tab::Overview,
            };
        }
        catalog.keep_selection_listed(cx);
        catalog
    }

    /// Shows a category, or a plugin whatever the search and the category were.
    pub fn reveal(
        &mut self,
        category: Option<Category>,
        id: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.search.update(cx, |search, cx| search.set_text("", cx));
        self.category = category;
        self.opened = id.is_some();
        if id.is_some() {
            self.selected = id;
        }
        self.keep_selection_listed(cx);
        cx.notify();
    }

    pub fn focus_search(&self, window: &mut Window, cx: &App) {
        window.focus(&self.search.focus_handle(cx));
    }

    /// The published plugins the list shows: the category's, those the search finds.
    pub(super) fn listed(&self, cx: &App) -> Vec<IndexEntry> {
        let Some(index) = peek(cx) else {
            return Vec::new();
        };
        filtered(&index, self.category, &self.search.read(cx).text())
    }

    fn keep_selection_listed(&mut self, cx: &mut Context<Self>) {
        // The catalog is on its way: the plugin a link leads to waits for it.
        if peek(cx).is_none() {
            return;
        }
        let listed = self.listed(cx);
        keep_selection(&mut self.selected, &listed);
    }

    pub(super) fn select(&mut self, id: SharedString, cx: &mut Context<Self>) {
        if self.selected.as_ref() != Some(&id) {
            self.selected = Some(id);
            self.tab = Tab::Overview;
            cx.notify();
        }
    }

    pub fn select_next(&mut self, step: isize, cx: &mut Context<Self>) {
        let listed = self.listed(cx);
        if listed.is_empty() {
            return;
        }
        let next = next_index(self.selected.as_ref(), &listed, step);
        self.select(listed[next].id.clone().into(), cx);
    }

    pub(super) fn set_category(&mut self, category: Option<Category>, cx: &mut Context<Self>) {
        self.category = category;
        self.keep_selection_listed(cx);
        cx.notify();
    }

    pub(super) fn install(
        &mut self,
        entry: IndexEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        install(entry, self.plugins.downgrade(), window, cx);
    }

    pub(super) fn retry(&mut self, cx: &mut Context<Self>) {
        cx.default_global::<Catalog>().error = None;
        fetch(cx).detach();
    }
}

impl Render for PluginCatalog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A scenario can't click Install: it names the plugin in the environment.
        #[cfg(feature = "scenario")]
        if let Some(entry) = self
            .scenario_install
            .as_ref()
            .and_then(|id| peek(cx).and_then(|index| index.plugin(id).cloned()))
        {
            self.scenario_install = None;
            cx.defer_in(window, move |this, window, cx| {
                this.install(entry, window, cx)
            });
        }
        self.shelf(window, cx).track_focus(&self.focus_handle)
    }
}
