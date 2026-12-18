use std::time::Duration;

use flux_plugin::api::events::Event;
use flux_plugin::api::picker::{PickerAnchor, PickerItem, PickerSpec};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, DismissEvent, SharedString, WeakEntity, Window, div, px, relative,
};

use crate::base::components as ui;
use crate::base::icons::plugin_icon;
use crate::base::picker::{PICKER_WIDTH, Picker, PickerDelegate, ROW_HEIGHT};
use crate::base::theme::{self, Theme};
use crate::i18n::tr;
use crate::plugins::PluginStore;
use crate::plugins::ui::picker::{MENU_ROW_HEIGHT, PluginPicker, Row, label_of, label_text, rows};
use crate::plugins::view::single_line;

/// How long the query rests before a live picker's plugin hears it.
const QUERY_DELAY: Duration = Duration::from_millis(150);

/// A menu (no search field) is as wide as its rows, within these bounds, and its rows lower — as
/// JetBrains' list popups.
/// A menu (no search field) is sized as Flux's context menus: their least width, their rows.
const MENU_MIN_WIDTH: f32 = crate::base::context_menu::MENU_MIN_WIDTH;

const MENU_MAX_WIDTH: f32 = 440.;

/// An item's avatar (API 0.5) in a searchable picker's row and in a menu's.
const AVATAR_SIZE: f32 = 22.;

const MENU_AVATAR_SIZE: f32 = 18.;

/// A searchable picker under an element (a board's dropdown) is a dropdown, not the palette.
const DROPDOWN_WIDTH: f32 = 440.;

/// The width of a character of the interface font at the list's size, for a menu's width.
const CHAR_WIDTH: f32 = 7.5;

/// A row's insets, the icon and the gaps.
const ROW_CHROME: f32 = 56.;

impl PluginPicker {
    pub(in crate::plugins::ui::picker) fn new(
        store: WeakEntity<PluginStore>,
        plugin: &str,
        id: u64,
        spec: &PickerSpec,
    ) -> Self {
        let mut picker = Self {
            store,
            plugin: plugin.to_string().into(),
            id,
            placeholder: single_line(&spec.placeholder).into(),
            searchable: spec.searchable,
            under_element: matches!(spec.anchor, PickerAnchor::Element(_)),
            placing: false,
            live: spec.live_query,
            empty_text: spec
                .empty_text
                .as_deref()
                .map(|text| single_line(text).into()),
            items: Vec::new(),
            loading: false,
            rows: Vec::new(),
            query: String::new(),
            answered: false,
            _query: None,
        };
        picker.set_items(spec.items.clone(), spec.loading, "");
        picker
    }

    pub(in crate::plugins::ui::picker) fn is(&self, plugin: &str, id: u64) -> bool {
        self.plugin == plugin && self.id == id
    }

    /// The plugin's (new) items, shown for `query`.
    pub(in crate::plugins::ui::picker) fn set_items(
        &mut self,
        items: Vec<PickerItem>,
        loading: bool,
        query: &str,
    ) {
        self.items = items;
        self.loading = loading;
        self.query = query.to_string();
        self.rows = rows(&self.items, if self.live { "" } else { query });
    }

    /// Tells the plugin its choice, once: an item's key, or none.
    pub(in crate::plugins::ui::picker) fn answer(&mut self, key: Option<String>, cx: &App) {
        if std::mem::replace(&mut self.answered, true) {
            return;
        }
        if let Some(store) = self.store.upgrade() {
            store
                .read(cx)
                .send_to(&self.plugin, Event::PickerChosen((self.id, key)));
        }
    }

    fn render_item(
        &self,
        item: &PickerItem,
        positions: &[usize],
        selected: bool,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let item_icon = item
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        // A person's or a chat's picture in place of the icon (API 0.5), as a list row's.
        let avatar = item.avatar.as_ref().map(|avatar| {
            let size = if self.searchable {
                AVATAR_SIZE
            } else {
                MENU_AVATAR_SIZE
            };
            crate::plugins::conversation::render_avatar(
                avatar,
                size,
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            )
        });
        let item_icon = match avatar {
            Some(_) => None,
            None => item_icon,
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap()
            .children(avatar)
            .children(item_icon.map(|item_icon| item_icon.render(ui.text_muted)))
            .child(div().min_w_0().flex_shrink().truncate().child(label_text(
                &item.label,
                positions,
                ui,
            )))
            // A detail keeps a part of the row; the label gives way first.
            .children(item.detail.as_deref().map(|detail| {
                div()
                    .flex_none()
                    .max_w(relative(0.45))
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(if selected { ui.text_muted } else { ui.dim })
                    .child(single_line(detail))
            }))
            .child(div().flex_1().min_w(px(8.)))
            .children(
                item.badge
                    .as_deref()
                    .map(|badge| ui::badge(single_line(badge), ui.text_muted)),
            )
            .into_any_element()
    }
}

impl PickerDelegate for PluginPicker {
    fn placeholder(&self) -> SharedString {
        self.placeholder.clone()
    }

    fn match_count(&self) -> usize {
        self.rows.len()
    }

    fn update_matches(&mut self, query: &str, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        let changed = self.query != query;
        self.query = query.to_string();
        if !self.live {
            self.rows = rows(&self.items, query);
            return;
        }
        if !changed {
            return;
        }
        // The plugin searches: it hears the query once the typing rests, and the spinner shows
        // until its answer.
        self.loading = true;
        let query = query.to_string();
        self._query = Some(cx.spawn(async move |picker, cx| {
            cx.background_executor().timer(QUERY_DELAY).await;
            picker
                .update(cx, |picker, cx| {
                    let delegate = &picker.delegate;
                    if let Some(store) = delegate.store.upgrade() {
                        store
                            .read(cx)
                            .send_to(&delegate.plugin, Event::PickerQuery((delegate.id, query)));
                    }
                })
                .ok();
        }));
    }

    fn confirm(&mut self, index: usize, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(Row::Item { index, .. }) = self.rows.get(index) else {
            return;
        };
        let key = self.items[*index].key.clone();
        self.answer(Some(key), cx);
        cx.emit(DismissEvent);
    }

    fn render_match(
        &mut self,
        index: usize,
        selected: bool,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        match self.rows.get(index) {
            Some(Row::Heading(heading)) => div()
                .size_full()
                .flex()
                .items_end()
                .pb(px(5.))
                .child(ui::section_label(heading.clone(), ui).truncate())
                .into_any_element(),
            Some(Row::Item { index, positions }) => match self.items.get(*index) {
                Some(item) => self.render_item(item, positions, selected, window, cx),
                None => div().into_any_element(),
            },
            None => div().into_any_element(),
        }
    }

    fn empty_message(&self) -> SharedString {
        if let Some(text) = &self.empty_text {
            return text.clone();
        }
        if self.loading {
            return tr("Searching…").into();
        }
        tr("No matches").into()
    }

    fn confirm_label(&self) -> &'static str {
        tr("choose")
    }

    fn selectable(&self, index: usize) -> bool {
        matches!(self.rows.get(index), Some(Row::Item { .. }))
    }

    fn searchable(&self) -> bool {
        self.searchable
    }

    fn loading(&self) -> bool {
        self.loading
    }

    fn width(&self) -> f32 {
        if self.searchable {
            return if self.under_element {
                DROPDOWN_WIDTH
            } else {
                PICKER_WIDTH
            };
        }
        // As wide as the longest row, estimated from its characters.
        let longest = self
            .items
            .iter()
            .map(|item| {
                let row = label_of(item).chars().count()
                    + item
                        .detail
                        .as_deref()
                        .map_or(0, |detail| detail.chars().count() + 2)
                    + item
                        .badge
                        .as_deref()
                        .map_or(0, |badge| badge.chars().count() + 3)
                    + if item.icon.is_some() || item.avatar.is_some() {
                        3
                    } else {
                        0
                    };
                let heading = item
                    .group
                    .as_deref()
                    .map_or(0, |group| group.chars().count());
                row.max(heading)
            })
            .max()
            .unwrap_or(0);
        (longest as f32 * CHAR_WIDTH + ROW_CHROME).clamp(MENU_MIN_WIDTH, MENU_MAX_WIDTH)
    }

    fn row_height(&self) -> f32 {
        if self.searchable {
            ROW_HEIGHT
        } else {
            MENU_ROW_HEIGHT
        }
    }

    fn show_footer(&self) -> bool {
        self.searchable
    }

    fn placed(&self) -> bool {
        !self.placing
    }
}
