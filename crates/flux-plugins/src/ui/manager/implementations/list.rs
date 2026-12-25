//! The installed plugins: the list and the card of the chosen one.

use flux_plugin::registry::ScanError;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::{ParamRow, link};
use crate::base::theme::{self, Theme, UiColors};
use crate::catalog;
use crate::i18n::{tr, trf, trn};
use crate::model::manager::{
    CHECK_UPDATES, GROUPS, Shown, group_label, is_essential, manager_params, members,
};
use crate::ui::manager::parts::{self, FACE};
use crate::ui::manager::{PluginManager, broken_row, plugin_face, status_line};

impl PluginManager {
    /// The list and the selected plugin.
    pub(super) fn installed(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let any = !self.plugins.read(cx).plugins().is_empty();
        let listed = self.listed(cx);
        let selected = self
            .selected
            .as_ref()
            .and_then(|id| listed.iter().find(|plugin| &plugin.id == id))
            .cloned();
        let opened = self.opened && selected.is_some();
        let rows = self.rows(&listed, any, cx);
        let card = match selected {
            Some(plugin) => self.card(&plugin, window, cx),
            None => vec![parts::empty(
                IconName::Puzzle,
                tr("Select a plugin to see its details"),
                "",
                None,
                ui,
            )],
        };
        let search = div()
            .w_full()
            .flex_none()
            .px(px(10.))
            .pt(px(10.))
            .pb(px(6.))
            .child(self.search.clone());
        let updates = manager_params(cx).into_iter().map(|mut param| {
            // The list is narrow: the search tells what it means.
            if param.id == CHECK_UPDATES {
                param.hint = SharedString::default();
            }
            ParamRow::new(param)
        });
        let footer = div()
            .w_full()
            .flex_none()
            .border_t_1()
            .border_color(ui.divider)
            .children(updates);
        parts::work(
            |list| list.child(search).child(rows).child(footer),
            |place| place.children(card),
            opened,
            window,
            ui,
        )
    }

    /// The updates, the groups of plugins, the folders that couldn't be read.
    fn rows(&self, listed: &[Shown], any: bool, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let mut rows: Vec<AnyElement> = Vec::new();
        let searching = !self.query(cx).trim().is_empty();
        let updates = self.updates(cx).len();
        if updates > 0 && !searching {
            rows.push(self.updates_row(updates, ui, cx));
        }
        for group in GROUPS {
            let members = members(listed, group);
            if members.is_empty() {
                continue;
            }
            rows.push(parts::group(group_label(group), ui));
            rows.extend(members.into_iter().map(|plugin| self.row(plugin, cx)));
        }
        // Folders whose manifest can't be read: listed, so that a plugin under development with a
        // mistake in its manifest doesn't just vanish.
        let broken: Vec<ScanError> = self.plugins.read(cx).scan_errors().to_vec();
        if !broken.is_empty() && !searching {
            rows.push(parts::group(tr("Couldn't Load"), ui));
            for (index, error) in broken.into_iter().enumerate() {
                rows.push(broken_row(index, error, ui).into_any_element());
            }
        }
        if !rows.is_empty() {
            return parts::rows("plugin-list", rows);
        }
        let (title, hint) = if any {
            (
                tr("No plugins found"),
                tr("Search looks in names, descriptions and authors."),
            )
        } else {
            (
                tr("No plugins yet"),
                tr("Take one from the catalog, or install it from a folder or an archive."),
            )
        };
        parts::empty(IconName::Puzzle, title, hint, None, ui)
    }

    fn updates_row(&self, updates: usize, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        div()
            .mt(px(2.))
            .p(px(8.))
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(theme::TEXT_SM))
            .child(icon(IconName::Download, ui.amber).size(px(14.)))
            .child(div().flex_1().min_w_0().truncate().child(trn(
                updates,
                "{n} update",
                "{n} updates",
            )))
            .child(
                link("plugins-update-all", tr("Update All"), ui)
                    .on_click(cx.listener(|this, _, window, cx| this.update_all(window, cx))),
            )
            .into_any_element()
    }

    /// A plugin in the list: its icon, its name, what it's doing, and its switch.
    fn row(&self, plugin: &Shown, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let on = plugin.on();
        let state = if let Some(progress) = catalog::progress(&plugin.id, cx) {
            parts::state(progress.label(), Some(ui.accent), ui.accent_text)
        } else if let Some(update) = self.update_of(&plugin.id, cx).filter(|_| on) {
            let text = trf("{0} is available", &[&update.version]);
            parts::state(text, Some(ui.amber), ui.amber)
        } else {
            status_line(plugin, ui)
        };
        let switch = (!is_essential(&plugin.id)).then(|| {
            let id = plugin.id.clone();
            let available = plugin.available();
            // Unavailable: dimmed, no hover; the change fades.
            ui::available(
                ui::switch(
                    SharedString::from(format!("plugin-switch-{}", plugin.id)),
                    on,
                    ui,
                ),
                available,
            )
            .when(available, |switch| {
                switch.on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.set_enabled(&id, !on, cx)
                }))
            })
            .into_any_element()
        });
        let id = plugin.id.clone();
        parts::row(
            format!("plugin-row-{}", plugin.id),
            self.selected.as_ref() == Some(&plugin.id),
            plugin_face(plugin, FACE, cx),
            plugin.name(),
            state,
            switch,
            ui,
        )
        .when(!on, |row| row.text_color(ui.text_muted))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select(id.clone(), cx);
            this.opened = true;
            cx.notify();
        }))
        .into_any_element()
    }
}
