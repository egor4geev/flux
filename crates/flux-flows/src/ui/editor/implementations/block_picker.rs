use flux_flow::EdgeId;
use gpui::{App, Context, Focusable, Window};

use crate::ui::editor::{CatalogCacheEntry, FlowsView};
use crate::view::catalog::{CatalogItem, collect_block_catalog};
use flux_base::theme::{Theme, UiColors};

impl FlowsView {
    /// Returns the grouped block catalog from an in-memory cache, rebuilding only when enabled
    /// plugins, UI language, or theme colors change (zero disk reads during render/hover/drag).
    pub(in crate::ui) fn catalog_groups(
        &self,
        ui: UiColors,
        cx: &App,
    ) -> Vec<(String, Vec<CatalogItem>)> {
        let plugin_gen = self
            .model(cx)
            .map_or(0, |m| m.read(cx).plugin_entries_gen());
        let lang = flux_base::i18n::lang_code();
        {
            let cache = self.catalog_cache.borrow();
            if let Some(entry) = cache.as_ref()
                && entry.plugin_gen == plugin_gen
                && entry.lang == lang
                && entry.accent == ui.accent
                && entry.island == ui.island
            {
                return entry.groups.clone();
            }
        }
        let groups = collect_block_catalog(ui, cx);
        *self.catalog_cache.borrow_mut() = Some(CatalogCacheEntry {
            plugin_gen,
            lang,
            accent: ui.accent,
            island: ui.island,
            groups: groups.clone(),
        });
        groups
    }

    pub(super) fn find_cached_catalog_item(
        &self,
        id: &str,
        ui: UiColors,
        cx: &App,
    ) -> Option<CatalogItem> {
        self.catalog_groups(ui, cx)
            .into_iter()
            .flat_map(|(_, items)| items)
            .find(|item| item.id == id)
    }

    pub(in crate::ui) fn open_block_picker(
        &mut self,
        insert_edge: Option<EdgeId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picker_open = true;
        self.picker_insert_edge = insert_edge;
        self.picker_selected = 0;
        self.picker_needs_scroll.set(true);
        self.hovered_edge = None;
        self.picker_search_input
            .update(cx, |inp, cx| inp.set_text("", cx));
        let handle = self.picker_search_input.focus_handle(cx);
        window.focus(&handle);
        cx.notify();
    }

    pub(in crate::ui) fn close_block_picker(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.picker_open {
            return;
        }
        self.picker_open = false;
        self.picker_insert_edge = None;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(in crate::ui) fn filtered_picker_ids(&self, cx: &App) -> Vec<String> {
        let ui = Theme::ui(cx);
        let inserting_wire = self.picker_insert_edge.is_some();
        let query = self.picker_search_input.read(cx).text().to_lowercase();
        let mut ids = Vec::new();
        for (group_name, items) in self.catalog_groups(ui, cx) {
            for item in items {
                if inserting_wire && item.is_trigger {
                    continue;
                }
                if query.is_empty()
                    || item.title.to_lowercase().contains(&query)
                    || item.subtitle.to_lowercase().contains(&query)
                    || item.source.to_lowercase().contains(&query)
                    || group_name.to_lowercase().contains(&query)
                {
                    ids.push(item.id);
                }
            }
        }
        ids
    }

    pub(super) fn confirm_picker_selection(&mut self, cx: &mut Context<Self>) {
        let ids = self.filtered_picker_ids(cx);
        let Some(chosen) = ids.get(self.picker_selected.min(ids.len().saturating_sub(1))) else {
            return;
        };
        let chosen = chosen.clone();
        let edge = self.picker_insert_edge.take();
        self.picker_open = false;
        self.spawn_catalog_item(&chosen, None, edge, cx);
    }
}
