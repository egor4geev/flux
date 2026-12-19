use std::time::{Duration, Instant};

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{History, PanelTab};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Corner, ElementId, Focusable, ListOffset, MouseDownEvent,
    SharedString, Window, anchored, deferred, div, list, point, px,
};

use crate::base::icons::{IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, motion};
use crate::i18n::tr;
use crate::plugins::emoji::{self, Emoji, Recent, Tone};
use crate::plugins::ui::conversation::panel::{
    EMOJI_CELL, GIF_GAP, GRID, Row, STICKER_COLUMNS, STICKER_ROW, STICKER_SIZE, gif_aspect,
    search_placeholder, slot, tab_title,
};
use crate::plugins::ui::conversation::view::{
    ClearSelection, Conversation, VISIBLE_EVERY, fit, render_picture,
};

/// The panel's size.
pub(in crate::plugins::ui::conversation::panel) const WIDTH: f32 = 360.;

const HEIGHT: f32 = 420.;

/// Between the panel and the field.
const GAP: f32 = 6.;

const TABS_HEIGHT: f32 = 42.;

const SEARCH_HEIGHT: f32 = 34.;

const STRIP_HEIGHT: f32 = 40.;

/// The grid's inset from the panel's sides.
pub(in crate::plugins::ui::conversation::panel) const INSET: f32 = 8.;

const HEADING_HEIGHT: f32 = 30.;

const EMOJI_SIZE: f32 = 24.;

const STICKER_CELL: f32 = GRID / STICKER_COLUMNS as f32;

/// A spinner's row, an empty tab's.
const LOADING_HEIGHT: f32 = 56.;

const EMPTY_HEIGHT: f32 = 120.;

/// `panel-searched` goes out this long after the typing stops.
pub(in crate::plugins::ui::conversation::panel) const SEARCH_DELAY: Duration =
    Duration::from_millis(300);

/// `panel-load-more` goes out with this many rows or fewer below the screen.
const MORE_WITHIN: usize = 4;

const STRIP_BUTTON: f32 = 30.;

/// The tooltips of the skin tones' circles.
const TONE_NAMES: [&str; emoji::TONES as usize] = [
    "No Skin Tone",
    "Light Skin Tone",
    "Medium-Light Skin Tone",
    "Medium Skin Tone",
    "Medium-Dark Skin Tone",
    "Dark Skin Tone",
];

impl Conversation {
    /// The ☺ button by the field (`tabs` — the composer's): accent while the panel is open.
    pub(in crate::plugins::ui::conversation) fn render_panel_button(
        &self,
        tabs: &[PanelTab],
        _window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let first = tabs.first().copied().unwrap_or(PanelTab::Emoji);
        let button = self.panel.button.clone();
        div()
            .flex_none()
            .on_children_prepainted(move |children, _, _| button.set(children.first().copied()))
            .child(
                ui::toggle_button("fg-panel-button", IconName::Smile, self.panel.open, ui)
                    .tooltip(ui::tooltip(tr("Emoji, Stickers and GIFs"), None))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if this.panel.open {
                            this.close_panel(window, cx);
                        } else {
                            this.open_panel(first, window, cx);
                        }
                    })),
            )
            .into_any_element()
    }

    /// Opens the panel on its last tab (the first of `tabs` the first time).
    fn open_panel(&mut self, first: PanelTab, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = self
            .spec
            .composer
            .as_ref()
            .map(|composer| composer.panel.clone())
            .unwrap_or_default();
        if !tabs.contains(&self.panel.tab) {
            self.panel.tab = first;
        }
        if self.panel.search.is_none() {
            let search = cx.new(|cx| {
                TextInput::new(search_placeholder(self.panel.tab), cx)
                    .borderless()
                    .icon(IconName::Search)
            });
            self.panel._search_events = Some(cx.subscribe_in(
                &search,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::Changed => this.panel_searched(cx),
                },
            ));
            self.panel.search = Some(search);
        }
        let recent = Recent::get(cx);
        self.panel.recent = recent.emoji.clone();
        self.panel.tone = recent.tone;
        self.panel.open = true;
        self.panel.opened += 1;
        let tab = self.panel.tab;
        self.show_tab(tab, cx);
        // The field keeps the keyboard.
        window.focus(&self.input.focus_handle(cx));
        cx.notify();
    }

    pub(in crate::plugins::ui::conversation) fn close_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.panel.open {
            return;
        }
        self.panel.open = false;
        self.panel.search_timer = None;
        self.panel.visible_timer = None;
        self.panel.visible_sent = None;
        // Each opening starts without a search: the plugin's tabs hear theirs is cleared.
        for tab in [PanelTab::Stickers, PanelTab::Gifs] {
            if !self.panel.queries[slot(tab)].trim().is_empty() {
                self.emit(UiEvent::PanelSearched((tab, String::new())), cx);
                *self.panel.content_mut(tab) = None;
            }
        }
        self.panel.queries = Default::default();
        if let Some(search) = self.panel.search.clone() {
            let focused = search.focus_handle(cx).is_focused(window);
            search.update(cx, |search, cx| search.set_text("", cx));
            if focused {
                window.focus(&self.input.focus_handle(cx));
            }
        }
        cx.notify();
    }

    /// Shows a tab: its search in the field, its rows from the top; a plugin's tab asks for its
    /// content (`panel-opened`, each time).
    fn show_tab(&mut self, tab: PanelTab, cx: &mut Context<Self>) {
        // A search still waiting for the typing to stop goes now, for the tab it was typed in.
        if self.panel.search_timer.take().is_some() {
            let left = self.panel.tab;
            let query = self.panel.queries[slot(left)].trim().to_string();
            self.emit(UiEvent::PanelSearched((left, query)), cx);
        }
        self.panel.tab = tab;
        self.panel.visible_timer = None;
        if let Some(search) = self.panel.search.clone() {
            let query = self.panel.queries[slot(tab)].clone();
            search.update(cx, |search, cx| {
                search.set_placeholder(search_placeholder(tab), cx);
                if search.text() != query {
                    search.set_text(&query, cx);
                }
            });
        }
        self.panel.rebuild(true);
        if tab != PanelTab::Emoji {
            self.panel.asked_more[slot(tab)] = false;
            self.emit(UiEvent::PanelOpened(tab), cx);
        }
        cx.notify();
    }

    /// The search field's text changed: the emoji tab searches at once; a plugin's tab tells the
    /// plugin when the typing stops.
    fn panel_searched(&mut self, cx: &mut Context<Self>) {
        let Some(search) = &self.panel.search else {
            return;
        };
        let text = search.read(cx).text();
        let tab = self.panel.tab;
        if self.panel.queries[slot(tab)] == text {
            return;
        }
        let changed = self.panel.queries[slot(tab)].trim() != text.trim();
        self.panel.queries[slot(tab)] = text;
        if !changed {
            return;
        }
        if tab == PanelTab::Emoji {
            self.panel.rebuild(true);
            cx.notify();
            return;
        }
        self.panel.search_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            this.update(cx, |this, cx| {
                this.panel.search_timer = None;
                let query = this.panel.queries[slot(tab)].trim().to_string();
                this.emit(UiEvent::PanelSearched((tab, query)), cx);
            })
            .ok();
        }));
    }

    /// An emoji chosen: into the field at the caret, remembered; the field takes the keyboard.
    fn choose_emoji(&mut self, emoji: &'static Emoji, window: &mut Window, cx: &mut Context<Self>) {
        let text = emoji::with_tone(emoji, self.panel.tone);
        self.input.update(cx, |input, cx| input.insert(text, cx));
        Recent::chose(emoji, cx);
        window.focus(&self.input.focus_handle(cx));
    }

    fn set_tone(&mut self, tone: Tone, cx: &mut Context<Self>) {
        self.panel.tone = tone;
        Recent::set_tone(tone, cx);
        cx.notify();
    }

    /// The strip's section chosen: the list scrolls to it.
    fn scroll_to_section(&mut self, section: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.panel.row_of(section) {
            self.panel.list.scroll_to(ListOffset {
                item_ix: row,
                offset_in_item: px(0.),
            });
            self.panel.current = section;
            cx.notify();
        }
    }

    /// After the list is laid out: the section in sight (the strip), the plugin's items on screen
    /// (`panel-visible`), the end near (`panel-load-more`).
    fn panel_sight(&mut self, cx: &mut Context<Self>) {
        let panel = &self.panel;
        if !panel.open || panel.rows.is_empty() {
            return;
        }
        let viewport = panel.list.viewport_bounds();
        let first = panel.list.logical_scroll_top().item_ix;
        let mut last = first;
        while last + 1 < panel.rows.len()
            && panel
                .list
                .bounds_for_item(last + 1)
                .is_some_and(|bounds| bounds.top() < viewport.bottom())
        {
            last += 1;
        }
        let current = panel.section_of(first);
        if current != panel.current {
            self.panel.current = current;
            cx.notify();
        }
        let tab = self.panel.tab;
        let Some(content) = self.panel.content(tab) else {
            return;
        };
        // The keys of the first and the last item on screen.
        let key = |row: &Row, first: bool| match row {
            Row::Items {
                section,
                start,
                end,
                ..
            } => {
                let items = &content.sections[*section].items;
                items
                    .get(if first { *start } else { end - 1 })
                    .map(|item| item.key.clone())
            }
            _ => None,
        };
        let rows = &self.panel.rows[first..=last.min(self.panel.rows.len() - 1)];
        let range = rows
            .iter()
            .find_map(|row| key(row, true))
            .zip(rows.iter().rev().find_map(|row| key(row, false)));
        let more = content.more == History::More
            && last + MORE_WITHIN + 1 >= self.panel.rows.len()
            && !self.panel.asked_more[slot(tab)];
        if more {
            self.panel.asked_more[slot(tab)] = true;
            self.emit(UiEvent::PanelLoadMore(tab), cx);
        }
        if let Some(range) = range
            && self.panel.visible_sent.as_ref() != Some(&range)
        {
            self.send_panel_visible(tab, range, cx);
        }
    }

    /// `panel-visible`, at most every [`VISIBLE_EVERY`]: one waiting for its turn goes
    /// when the period is over (the range then on screen).
    fn send_panel_visible(
        &mut self,
        tab: PanelTab,
        range: (String, String),
        cx: &mut Context<Self>,
    ) {
        let due = self
            .panel
            .visible_at
            .is_none_or(|at| at.elapsed() >= VISIBLE_EVERY);
        if due {
            self.panel.visible_at = Some(Instant::now());
            self.panel.visible_sent = Some(range.clone());
            self.panel.visible_timer = None;
            self.emit(UiEvent::PanelVisible((tab, range.0, range.1)), cx);
            return;
        }
        if self.panel.visible_timer.is_some() {
            return;
        }
        self.panel.visible_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(VISIBLE_EVERY).await;
            this.update(cx, |this, cx| {
                this.panel.visible_timer = None;
                this.panel.visible_at = None;
                this.panel_sight(cx);
            })
            .ok();
        }));
    }

    /// The panel over the feed while it is open, by the field's right edge (a popover drawn
    /// above everything; its keys are the conversation's, not the field's).
    pub(in crate::plugins::ui::conversation) fn render_panel(
        &self,
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> Option<AnyElement> {
        if !self.panel.open {
            return None;
        }
        let field = self.field_bounds.get()?;
        let tabs = self.spec.composer.as_ref()?.panel.clone();
        let ui = Theme::ui(cx);
        let corner = point(field.right(), field.top() - px(GAP));
        let button = self.panel.button.clone();
        let weak = cx.entity().downgrade();
        let list = div()
            .flex_1()
            .min_h_0()
            .px(px(INSET))
            .on_children_prepainted(move |_, _, cx| {
                weak.update(cx, |this, cx| this.panel_sight(cx)).ok();
            })
            .child(
                list(
                    self.panel.list.clone(),
                    cx.processor(|this, ix, window, cx| this.render_panel_row(ix, window, cx)),
                )
                .size_full(),
            );
        let panel = ui::popover(ui)
            .id("fg-panel")
            .occlude()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .flex()
            .flex_col()
            .on_mouse_down_out(
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    // ☺ itself closes it by its click.
                    if button.get().is_some_and(|at| at.contains(&event.position)) {
                        return;
                    }
                    this.close_panel(window, cx);
                }),
            )
            // Esc in the panel's search: closes it, the field gets the keyboard.
            .capture_action(cx.listener(|this, _: &ClearSelection, window, cx| {
                cx.stop_propagation();
                this.close_panel(window, cx);
            }))
            .child(self.render_panel_tabs(&tabs, ui, cx))
            .child(self.render_panel_search(ui, cx))
            .child(list)
            .child(ui::divider(ui))
            .child(self.render_panel_strip(window, cx));
        let panel = motion::Appear::pop((1., 1.)).apply_from(
            ("fg-panel-appear", self.panel.opened as usize),
            corner,
            panel,
        );
        Some(
            deferred(
                anchored()
                    .anchor(Corner::BottomRight)
                    .position(corner)
                    .snap_to_window_with_margin(px(crate::base::popup::WINDOW_MARGIN))
                    .child(panel),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    /// The tabs at the panel's top, the selected one on a gliding pill.
    fn render_panel_tabs(
        &self,
        tabs: &[PanelTab],
        ui: UiColors,
        cx: &mut Context<Conversation>,
    ) -> impl IntoElement + use<> {
        let selected = tabs.iter().position(|tab| *tab == self.panel.tab);
        let pill = self.panel.segments.pill(selected, "fg-panel-tab-pill", ui);
        let own_backdrop = pill.is_none();
        let segments = self.panel.segments.clone();
        let tabs = tabs.iter().enumerate().map(|(index, tab)| {
            let tab = *tab;
            let on = selected == Some(index);
            div()
                .id(("fg-panel-tab", index))
                .flex_1()
                .h(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .text_size(px(theme::TEXT_SM))
                .text_color(if on { ui.foreground } else { ui.text_muted })
                .when(on, |chip| chip.font_weight(gpui::FontWeight::MEDIUM))
                .when(on && own_backdrop, |chip| chip.bg(ui.list_selected))
                .when(!on, |chip| {
                    chip.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.panel.tab != tab {
                        this.show_tab(tab, cx);
                    }
                }))
                .child(segments.measure(index))
                .child(tab_title(tab))
        });
        div()
            .flex_none()
            .h(px(TABS_HEIGHT))
            .px(px(INSET + 2.))
            .pt(px(8.))
            .pb(px(6.))
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .gap_1()
                    .child(self.panel.segments.measure_origin())
                    .children(pill)
                    .children(tabs),
            )
    }

    /// The search field, with the skin tones' circles on the emoji tab.
    fn render_panel_search(&self, ui: UiColors, cx: &mut Context<Conversation>) -> AnyElement {
        let tones = (self.panel.tab == PanelTab::Emoji).then(|| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(3.))
                .children((0..emoji::TONES).map(|tone| {
                    let on = tone == self.panel.tone;
                    div()
                        .id(("fg-panel-tone", usize::from(tone)))
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .cursor_pointer()
                        .border_1()
                        .border_color(if on {
                            ui.accent
                        } else {
                            gpui::transparent_black()
                        })
                        .when(!on, |ring| {
                            ring.hover(move |style| style.border_color(ui.hover))
                        })
                        .tooltip(ui::tooltip(tr(TONE_NAMES[usize::from(tone)]), None))
                        .on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| this.set_tone(tone, cx)),
                        )
                        .child(
                            div()
                                .size(px(12.))
                                .rounded_full()
                                .bg(emoji::tone_swatch(tone)),
                        )
                }))
        });
        div()
            .flex_none()
            .h(px(SEARCH_HEIGHT))
            .mx(px(INSET + 2.))
            .mb(px(4.))
            .pl(px(8.))
            .pr(px(6.))
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.input_background)
            .border_1()
            .border_color(ui.input_border)
            .child(div().flex_1().min_w_0().children(self.panel.search.clone()))
            .children(tones)
            .into_any_element()
    }

    /// The strip of the tab's sections at the panel's foot: the one in sight marked.
    fn render_panel_strip(
        &self,
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let button =
            |index: usize, glyph: AnyElement, title: SharedString, cx: &mut Context<Self>| {
                let on = index == self.panel.current;
                div()
                    .id(("fg-panel-section", index))
                    .flex_none()
                    .size(px(STRIP_BUTTON))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .when(on, |button| button.bg(ui.list_selected))
                    .when(!on, |button| button.hover(move |style| style.bg(ui.hover)))
                    .when(!title.is_empty(), |button| {
                        button.tooltip(ui::tooltip(title.clone(), None))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.scroll_to_section(index, cx)
                    }))
                    .child(glyph)
                    .into_any_element()
            };
        let mut buttons = Vec::new();
        match self.panel.tab {
            PanelTab::Emoji => {
                // The search's results have no sections to go to.
                if self.panel.queries[0].trim().is_empty() {
                    for (index, section) in self.panel.emoji.iter().enumerate() {
                        let glyph = match section.icon {
                            Some(glyph) => div()
                                .text_size(px(18.))
                                .line_height(px(STRIP_BUTTON))
                                .child(glyph)
                                .into_any_element(),
                            None => icon(IconName::Clock, ui.text_muted).into_any_element(),
                        };
                        buttons.push(button(index, glyph, tr(section.title).into(), cx));
                    }
                }
            }
            tab => {
                if let Some(content) = self.panel.content(tab) {
                    for (index, section) in content.sections.iter().enumerate() {
                        let Some(spec) = section
                            .icon
                            .as_ref()
                            .or(section.items.first().map(|item| &item.image))
                        else {
                            continue;
                        };
                        let size = fit(spec.width, spec.height, 24., 24.);
                        let glyph =
                            render_picture(spec, size, &self.plugin, cx.entity_id(), window, cx);
                        buttons.push(button(index, glyph, section.title.clone().into(), cx));
                    }
                }
            }
        }
        div()
            .id("fg-panel-strip")
            .flex_none()
            .h(px(STRIP_HEIGHT))
            .px(px(INSET))
            .flex()
            .items_center()
            .gap(px(2.))
            .overflow_x_scroll()
            .children(buttons)
            .into_any_element()
    }

    /// A row of the tab's list.
    fn render_panel_row(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(row) = self.panel.rows.get(ix).cloned() else {
            return div().into_any_element();
        };
        match row {
            Row::Heading(section) => {
                let title = match self.panel.tab {
                    PanelTab::Emoji => self
                        .panel
                        .emoji
                        .get(section)
                        .map(|section| SharedString::from(tr(section.title))),
                    tab => self
                        .panel
                        .content(tab)
                        .and_then(|content| content.sections.get(section))
                        .map(|section| SharedString::from(section.title.clone())),
                };
                div()
                    .h(px(HEADING_HEIGHT))
                    .px(px(6.))
                    .pb(px(6.))
                    .flex()
                    .items_end()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(ui.dim)
                    .children(title)
                    .into_any_element()
            }
            Row::Items {
                section,
                start,
                end,
                height,
            } => match self.panel.tab {
                PanelTab::Emoji => self.render_emoji_row(section, start..end, ui, cx),
                tab => self.render_items_row(tab, section, start..end, height, window, cx),
            },
            Row::Loading => div()
                .h(px(LOADING_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .child(ui::pulse_dot("fg-panel-loading", 8., ui.accent))
                .into_any_element(),
            Row::Empty => div()
                .h(px(EMPTY_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(
                    if self.panel.queries[slot(self.panel.tab)].trim().is_empty() {
                        tr("Nothing here yet")
                    } else {
                        tr("Nothing found")
                    },
                )
                .into_any_element(),
        }
    }

    fn render_emoji_row(
        &self,
        section: usize,
        range: std::ops::Range<usize>,
        ui: UiColors,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let Some(items) = self.panel.emoji.get(section) else {
            return div().into_any_element();
        };
        let tone = self.panel.tone;
        let cells = items.items[range.clone()]
            .iter()
            .enumerate()
            .map(|(at, emoji)| {
                let emoji: &'static Emoji = emoji;
                div()
                    .id(ElementId::from((
                        "fg-panel-emoji",
                        (section << 16) | (range.start + at),
                    )))
                    .flex_none()
                    .size(px(EMOJI_CELL))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .text_size(px(EMOJI_SIZE))
                    .line_height(px(EMOJI_CELL))
                    .tooltip(ui::tooltip(emoji.local_name(), None))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.choose_emoji(emoji, window, cx)
                    }))
                    .child(emoji::with_tone(emoji, tone))
            });
        div()
            .h(px(EMOJI_CELL))
            .flex()
            .children(cells)
            .into_any_element()
    }

    /// A row of stickers (each fit into its square) or GIFs (each as wide as its proportions).
    fn render_items_row(
        &self,
        tab: PanelTab,
        section: usize,
        range: std::ops::Range<usize>,
        height: f32,
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(items) = self
            .panel
            .content(tab)
            .and_then(|content| content.sections.get(section))
            .map(|section| {
                &section.items
                    [range.start.min(section.items.len())..range.end.min(section.items.len())]
            })
        else {
            return div().into_any_element();
        };
        let gifs = tab == PanelTab::Gifs;
        // A full row of GIFs: their widths fill it; the last row keeps their own.
        let total: f32 = items.iter().map(gif_aspect).sum();
        let room = GRID - GIF_GAP * items.len().saturating_sub(1) as f32;
        let full = (total * height - room).abs() < height;
        let cells: Vec<AnyElement> = items
            .iter()
            .enumerate()
            .map(|(at, item)| {
                let key = item.key.clone();
                let media_key = format!("panel/{}", item.key);
                let id = ElementId::from(("fg-panel-item", (section << 16) | (range.start + at)));
                let cell = if gifs {
                    let width = if full {
                        room * gif_aspect(item) / total
                    } else {
                        (gif_aspect(item) * height).floor()
                    };
                    let gif = self.media.render_gif(
                        &media_key,
                        item.video.as_deref(),
                        &item.image,
                        (width, height),
                        window,
                        cx,
                    );
                    div()
                        .id(id)
                        .flex_none()
                        .w(px(width))
                        .h(px(height))
                        .cursor_pointer()
                        .hover(|style| style.opacity(0.85))
                        .child(gif)
                } else {
                    let size = fit(
                        item.image.width,
                        item.image.height,
                        STICKER_SIZE,
                        STICKER_SIZE,
                    );
                    let sticker =
                        self.media
                            .render_animation(&media_key, &item.image, size, window, cx);
                    div()
                        .id(id)
                        .flex_none()
                        .w(px(STICKER_CELL))
                        .h(px(STICKER_ROW))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(ui::RADIUS_MD))
                        .cursor_pointer()
                        .hover(move |style| style.bg(ui.hover))
                        .when_some(item.emoji.clone(), |cell, emoji| {
                            cell.tooltip(ui::tooltip(emoji, None))
                        })
                        .child(sticker)
                };
                cell.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.emit(UiEvent::PanelChosen((tab, key.clone())), cx)
                }))
                .into_any_element()
            })
            .collect();
        div()
            .h(px(height + if gifs { GIF_GAP } else { 0. }))
            .flex()
            .gap(px(if gifs { GIF_GAP } else { 0. }))
            .children(cells)
            .into_any_element()
    }
}
