use std::ops::Range;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, Context, DismissEvent, Entity,
    EventEmitter, FocusHandle, Focusable, Hsla, Render, ScrollStrategy, SharedString,
    UniformListScrollHandle, Window, div, px, uniform_list,
};

use crate::api::PickerDelegate;
use crate::components::{self as ui, RADIUS_SM};
use crate::i18n::tr;
use crate::icons::icon;
use crate::input::{InputEvent, TextInput};
use crate::motion::{self, TransitionExt as _};
use crate::theme::{self, Theme, UiColors};
use crate::ui::picker::{
    Confirm, DeleteSelected, Dismiss, ListHeight, Picker, SelectFirst, SelectLast, SelectNext,
    SelectNextPage, SelectPrevious, SelectPreviousPage,
};

/// Height of a list row.
pub const ROW_HEIGHT: f32 = 32.;

/// How many rows are visible without scrolling; a low window shows fewer ([`visible_rows`]).
pub const MAX_VISIBLE_ROWS: usize = 12;

const MIN_VISIBLE_ROWS: usize = 3;

pub const PICKER_WIDTH: f32 = 620.;

/// The share of the window's height the rows may take.
const ROWS_SHARE: f32 = 0.52;

/// What stays free at the sides of a window narrower than the list.
const SIDE_MARGIN: f32 = 16.;

/// Header with the query and footer with hints.
pub const HEADER_HEIGHT: f32 = 46.;

pub const FOOTER_HEIGHT: f32 = 34.;

/// Inset of the rows from the panel edges, and of the list from the header and footer.
pub const LIST_INSET: f32 = 6.;

/// The height of the message shown instead of an empty list: under a query, and in a short menu.
const EMPTY_HEIGHT: f32 = 168.;

const EMPTY_MENU_HEIGHT: f32 = ROW_HEIGHT * 2.;

/// The rows of an empty list that is still loading, by their widths.
const SKELETON_WIDTHS: [f32; 4] = [280., 372., 228., 324.];

/// A new height of the list this soon after the query changed is still the typing's (a search
/// finishing in steps): it comes at once.
const TYPING_SETTLE: Duration = Duration::from_millis(300);

/// The rows, `row` px high, that show without scrolling in a window `height` px high.
fn visible_rows(height: f32, row: f32) -> usize {
    ((height * ROWS_SHARE / row) as usize).clamp(MIN_VISIBLE_ROWS, MAX_VISIBLE_ROWS)
}

impl<D: PickerDelegate> EventEmitter<DismissEvent> for Picker<D> {}

impl<D: PickerDelegate> Picker<D> {
    /// Selects row `index` (clamped) and scrolls to it.
    pub fn set_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let count = self.delegate.match_count();
        if count == 0 {
            return;
        }
        self.selected = index.min(count - 1);
        self.clamp_selection();
        self.scroll
            .scroll_to_item(self.selected, gpui::ScrollStrategy::Center);
        cx.notify();
    }

    /// The first row that can be selected, scrolled to the top: the delegate's matches changed
    /// on their own (a plugin's new items).
    pub fn select_first(&mut self, cx: &mut Context<Self>) {
        self.selected = self.next_selectable(0).unwrap_or(0);
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// The query typed so far.
    pub fn query(&self, cx: &App) -> String {
        self.query.read(cx).text()
    }

    /// The first row from `index` on that can be selected.
    fn next_selectable(&self, index: usize) -> Option<usize> {
        (index..self.delegate.match_count()).find(|&row| self.delegate.selectable(row))
    }

    /// The last row up to `index` that can be selected.
    fn previous_selectable(&self, index: usize) -> Option<usize> {
        let count = self.delegate.match_count();
        if count == 0 {
            return None;
        }
        (0..=index.min(count - 1))
            .rev()
            .find(|&row| self.delegate.selectable(row))
    }

    fn delete_selected(&mut self, _: &DeleteSelected, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected < self.delegate.match_count() {
            self.delegate.delete(self.selected, window, cx);
        }
    }

    pub fn new(mut delegate: D, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| {
            TextInput::new(delegate.placeholder(), cx)
                .borderless()
                .large()
        });
        let subscription = cx.subscribe_in(&query, window, Self::on_query_event);
        delegate.update_matches("", window, cx);
        let mut picker = Self {
            delegate,
            query,
            focus: cx.focus_handle(),
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            height: ListHeight::default(),
            _subscription: subscription,
        };
        picker.selected = picker.next_selectable(0).unwrap_or(0);
        picker
    }

    fn on_query_event(
        &mut self,
        query: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Changed => {
                self.height.typed = Some(Instant::now());
                let text = query.read(cx).text();
                self.delegate.update_matches(&text, window, cx);
                self.selected = self.next_selectable(0).unwrap_or(0);
                self.scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
        }
    }

    /// The key of the list's height glide for a list `target` high: the height glides to a new
    /// target when only the items changed — a project still being walked, a plugin's new items,
    /// loading → loaded; when the query changed since the height last did, or just now (a search
    /// finishing in steps), it jumps — typing stays instant.
    fn height_key(&mut self, target: f32, cx: &App) -> usize {
        let height = &mut self.height;
        if height.target == Some(target) {
            return height.key;
        }
        let query = self.query.read(cx).text();
        let typed = height.query != query
            || height
                .typed
                .is_some_and(|typed| typed.elapsed() < TYPING_SETTLE);
        if height.target.is_some() && typed {
            height.key += 1;
        }
        height.target = Some(target);
        height.query = query;
        height.key
    }

    fn clamp_selection(&mut self) {
        let count = self.delegate.match_count();
        self.selected = self.selected.min(count.saturating_sub(1));
        if count > 0 && !self.delegate.selectable(self.selected) {
            self.selected = self
                .next_selectable(self.selected)
                .or_else(|| self.previous_selectable(self.selected))
                .unwrap_or(self.selected);
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let count = self.delegate.match_count();
        if count == 0 {
            return;
        }
        let index = index.min(count - 1);
        // A heading is passed by in the direction of the move; past the last row there is none.
        let index = if index >= self.selected {
            self.next_selectable(index)
                .or_else(|| self.previous_selectable(index))
        } else {
            self.previous_selectable(index)
                .or_else(|| self.next_selectable(index))
        };
        let Some(index) = index else {
            return;
        };
        // Scroll the minimum amount: moving up, the row snaps to the top edge; moving down, to the
        // bottom edge.
        let strategy = if index < self.selected {
            ScrollStrategy::Top
        } else {
            ScrollStrategy::Bottom
        };
        // Going up to a group's first row shows its heading too.
        let shown = match strategy {
            ScrollStrategy::Top if index > 0 && !self.delegate.selectable(index - 1) => index - 1,
            _ => index,
        };
        self.selected = index;
        self.scroll.scroll_to_item(shown, strategy);
        cx.notify();
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected + 1, cx);
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected.saturating_sub(1), cx);
    }

    /// A page is what shows, less a row: the last one seen stays in sight.
    fn page(&self, window: &Window) -> usize {
        let height = f32::from(window.viewport_size().height);
        visible_rows(height, self.delegate.row_height()) - 1
    }

    fn select_next_page(
        &mut self,
        _: &SelectNextPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select(self.selected + self.page(window), cx);
    }

    fn select_previous_page(
        &mut self,
        _: &SelectPreviousPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select(self.selected.saturating_sub(self.page(window)), cx);
    }

    fn select_first_row(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.select(0, cx);
    }

    fn select_last_row(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.delegate.match_count().saturating_sub(1), cx);
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected < self.delegate.match_count() && self.delegate.selectable(self.selected) {
            self.delegate.confirm(self.selected, window, cx);
        }
    }

    /// What stands in place of the rows, and its height: bars while they are coming, else a message.
    fn render_empty(&self, ui: UiColors) -> (AnyElement, f32) {
        let loading = self.delegate.loading();
        let message = self.delegate.empty_message();
        if !self.delegate.searchable() {
            let menu = div()
                .h(px(EMPTY_MENU_HEIGHT))
                .px_4()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .text_color(ui.dim)
                .when(loading, |empty| empty.child(pulse(ui.accent)))
                .child(div().truncate().child(message));
            return (menu.into_any_element(), EMPTY_MENU_HEIGHT);
        }
        let empty = if loading {
            div()
                .h(px(EMPTY_HEIGHT))
                .px_4()
                .pt_3()
                .flex()
                .flex_col()
                .gap(px(21.))
                .children(SKELETON_WIDTHS.map(|width| ui::skeleton(width, ui)))
        } else {
            let icon = self.delegate.query_icon();
            ui::empty_state(icon, message, self.delegate.empty_detail(), ui).h(px(EMPTY_HEIGHT))
        };
        (empty.into_any_element(), EMPTY_HEIGHT)
    }

    fn render_row(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let selected = index == self.selected;
        let selectable = self.delegate.selectable(index);
        let content = self.delegate.render_match(index, selected, window, cx);
        // The outer block spans the full width of the list (uniform_list measures the row height
        // from it); the inner one is a rounded background inset from the panel edges.
        let row = div()
            .id(index)
            .size_full()
            .px_2p5()
            .flex()
            .items_center()
            .overflow_hidden()
            .rounded(px(RADIUS_SM));
        let row = if selectable {
            row.cursor_pointer()
                .when(selected, |row| row.bg(ui.list_selected))
                .when(!selected, |row| row.hover(|style| style.bg(ui.hover)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.selected = index;
                    this.confirm(&Confirm, window, cx);
                }))
        } else {
            row
        };
        div()
            .w_full()
            .h(px(self.delegate.row_height()))
            .px(px(LIST_INSET))
            .child(row.child(content))
            .into_any_element()
    }
}

impl<D: PickerDelegate> Focusable for Picker<D> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.delegate.searchable() {
            self.query.focus_handle(cx)
        } else {
            self.focus.clone()
        }
    }
}

impl<D: PickerDelegate> Render for Picker<D> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        self.clamp_selection();
        let count = self.delegate.match_count();
        let searchable = self.delegate.searchable();
        let loading = self.delegate.loading();
        let row_height = self.delegate.row_height();
        let viewport = window.viewport_size();
        let (list, height) = if count == 0 {
            self.render_empty(ui)
        } else {
            let rows = visible_rows(f32::from(viewport.height), row_height);
            let height = row_height * count.min(rows) as f32;
            let list = uniform_list(
                "picker-matches",
                count,
                cx.processor(|this, range: Range<usize>, window, cx| {
                    range
                        .map(|index| this.render_row(index, window, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(self.scroll.clone())
            .h(px(height))
            .into_any_element();
            (list, height)
        };
        // The list keeps its own height (its scrolling counts on it); what shows of it glides.
        let key = self.height_key(height, cx);
        let list = div().overflow_hidden().child(list).with_transition(
            ("picker-list-height", key),
            height,
            motion::SMOOTH,
            |list, height| list.h(px(height)),
        );
        let footer = self
            .delegate
            .show_footer()
            .then(|| self.delegate.render_footer(window, cx))
            .flatten();
        let delete_label = self.delegate.delete_label();
        let delete_keys = crate::keymap::shortcut("picker::DeleteSelected", "cmd-backspace");
        let header = searchable.then(|| {
            div()
                .flex_none()
                .h(px(HEADER_HEIGHT))
                .px_4()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(icon(self.delegate.query_icon(), ui.text_muted).size(px(16.)))
                .child(div().flex_1().min_w_0().child(self.query.clone()))
                .when(loading, |header| header.child(pulse(ui.accent)))
        });
        let hints = self.delegate.show_footer().then(|| {
            div()
                .flex_none()
                .h(px(FOOTER_HEIGHT))
                .px_4()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(div().min_w_0().truncate().children(footer))
                .child(ui::hint_bar(
                    &[("↑↓", tr("navigate")), ("↵", self.delegate.confirm_label())]
                        .into_iter()
                        .chain(delete_label.map(|label| (delete_keys.as_str(), label)))
                        .chain([("esc", tr("close"))])
                        .collect::<Vec<_>>(),
                    ui,
                ))
        });
        let room = f32::from(viewport.width) - 2. * SIDE_MARGIN;
        let popover = ui::window(ui)
            .key_context(self.delegate.key_context())
            .when(!searchable, |popover| popover.track_focus(&self.focus))
            .w(px(self.delegate.width().min(room)))
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::select_next_page))
            .on_action(cx.listener(Self::select_previous_page))
            .on_action(cx.listener(Self::select_first_row))
            .on_action(cx.listener(Self::select_last_row))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(Self::delete_selected))
            .when_some(header, |popover, header| {
                popover.child(header).child(ui::divider(ui))
            })
            .child(div().py(px(LIST_INSET)).child(list))
            .when_some(hints, |popover, hints| {
                popover.child(ui::divider(ui)).child(hints)
            });
        if self.delegate.placed() {
            popover.into_any_element()
        } else {
            // Waiting for its place: not seen, no mouse — the query field already has the keys.
            motion::inert(popover.opacity(0.)).into_any_element()
        }
    }
}

/// The heading of a group of rows, in place of a row ([`PickerDelegate::selectable`] says no).
pub fn picker_heading(text: impl Into<SharedString>, ui: UiColors) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_end()
        .pb(px(5.))
        .child(ui::section_label(text, ui).truncate())
        .into_any_element()
}

/// A pulsing dot: the matches are still coming (as Find in Files' search in progress); still when
/// motion is off.
fn pulse(color: Hsla) -> AnyElement {
    let dot = div().flex_none().size(px(7.)).rounded(px(4.)).bg(color);
    if !motion::enabled() {
        return dot.into_any_element();
    }
    dot.with_animation(
        "picker-loading",
        Animation::new(Duration::from_millis(900)).repeat(),
        |dot, delta| dot.opacity(0.3 + 0.7 * (1. - (2. * delta - 1.).abs())),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_low_window_shows_fewer_rows() {
        assert_eq!(visible_rows(820., ROW_HEIGHT), MAX_VISIBLE_ROWS);
        assert_eq!(visible_rows(410., ROW_HEIGHT), 6);
        assert_eq!(visible_rows(120., ROW_HEIGHT), MIN_VISIBLE_ROWS);
    }
}
