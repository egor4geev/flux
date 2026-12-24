use std::ops::Range;

use flux_base::i18n::{tr, trf};
use flux_base::input::{InputEvent, TextInput};
use flux_base::picker::{
    Confirm, Dismiss, SelectFirst, SelectLast, SelectNext, SelectNextPage, SelectPrevious,
    SelectPreviousPage,
};
use flux_base::popup::WINDOW_MARGIN;
use flux_base::theme::Theme;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, EventEmitter, FocusHandle, Focusable,
    Render, ScrollStrategy, UniformListScrollHandle, Window, div, px, uniform_list,
};

use crate::locations::{Entry, ListKind, LocationRow, count, entries};
use crate::navigation::Place;
use crate::ui::popup::{ROW_HEIGHT, card, field, note};
use crate::ui::usages::{ConfirmPlace, UsagesCard, file_row, place_row};

const CARD_WIDTH: f32 = 620.;

const MAX_VISIBLE_ROWS: usize = 10;

/// The list takes at most this share of the window's height.
const MAX_HEIGHT_SHARE: f32 = 0.42;

/// A page of ↑↓, as the mock-up's lists have it.
const PAGE: isize = 8;

/// The card's height with a full list: which side of the line it goes to.
pub const CARD_HEIGHT: f32 = ROW_HEIGHT * MAX_VISIBLE_ROWS as f32 + 75.;

impl EventEmitter<DismissEvent> for UsagesCard {}

impl Focusable for UsagesCard {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl UsagesCard {
    /// The card with `rows`, or waiting for them ([`Self::set_rows`]).
    pub fn new(
        kind: ListKind,
        rows: Option<Vec<LocationRow>>,
        origin: Option<Place>,
        on_confirm: ConfirmPlace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = match &kind {
            ListKind::Definitions => tr("Filter definitions…").to_string(),
            ListKind::Usages {
                symbol: Some(symbol),
            } => trf("Filter usages of “{0}”…", &[symbol]),
            ListKind::Usages { symbol: None } => tr("Filter usages…").to_string(),
        };
        let input = cx.new(|cx| TextInput::new(placeholder, cx).borderless());
        let subscription = cx.subscribe_in(&input, window, |this, _, event, _, cx| match event {
            InputEvent::Changed => this.filter(cx),
        });
        let mut card = Self {
            kind,
            rows,
            entries: Vec::new(),
            selected: 0,
            input,
            scroll: UniformListScrollHandle::new(),
            on_confirm,
            origin,
            _subscription: subscription,
        };
        card.filter(cx);
        card
    }

    /// The server answered.
    pub fn set_rows(&mut self, rows: Vec<LocationRow>, cx: &mut Context<Self>) {
        self.rows = Some(rows);
        self.filter(cx);
    }

    /// The filter's text or the places changed: the first of those it leaves is selected.
    fn filter(&mut self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).text();
        self.entries = entries(self.rows.as_deref().unwrap_or_default(), &query);
        self.selected = place_from(&self.entries, 0, 1).unwrap_or(0);
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn select(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let Some(index) = index else {
            return;
        };
        let strategy = if index < self.selected {
            ScrollStrategy::Top
        } else {
            ScrollStrategy::Bottom
        };
        self.selected = index;
        // The name of the first place's file comes into view with it.
        let shown = match index.checked_sub(1).map(|above| self.entries[above]) {
            Some(Entry::File(_)) if strategy == ScrollStrategy::Top => index - 1,
            _ => index,
        };
        self.scroll.scroll_to_item(shown, strategy);
        cx.notify();
    }

    /// To the next (or previous) place, around the ends.
    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let target = if down {
            place_from(&self.entries, self.selected as isize + 1, 1)
                .or_else(|| place_from(&self.entries, 0, 1))
        } else {
            let last = self.entries.len() as isize - 1;
            place_from(&self.entries, self.selected as isize - 1, -1)
                .or_else(|| place_from(&self.entries, last, -1))
        };
        self.select(target, cx);
    }

    /// A page up or down, or to an end.
    fn leap(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.entries.len() as isize - 1;
        let target = (self.selected as isize)
            .saturating_add(by)
            .clamp(0, last.max(0));
        let way = by.signum();
        let index = place_from(&self.entries, target, way)
            .or_else(|| place_from(&self.entries, target, -way));
        self.select(index, cx);
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let row = match (self.entries.get(self.selected), &self.rows) {
            (Some(Entry::Place(row)), Some(rows)) => &rows[*row],
            _ => return,
        };
        let (target, origin) = (row.target.clone(), self.origin.clone());
        cx.emit(DismissEvent);
        (self.on_confirm.clone())(target, origin, window, cx);
    }

    fn render_entries(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = Theme::get(cx);
        let rows = self.rows.as_deref().unwrap_or_default();
        let mut elements = Vec::with_capacity(range.len());
        for index in range {
            let element = match self.entries.get(index) {
                Some(&Entry::File(row)) => file_row(&rows[row], theme.ui).into_any_element(),
                Some(&Entry::Place(row)) => {
                    place_row(index, &rows[row], index == self.selected, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.selected = index;
                            this.confirm(window, cx)
                        }))
                        .into_any_element()
                }
                None => div().into_any_element(),
            };
            elements.push(element);
        }
        elements
    }
}

/// The first place at `from` or further in the direction of `step`.
fn place_from(entries: &[Entry], from: isize, step: isize) -> Option<usize> {
    let mut at = from;
    loop {
        let index = usize::try_from(at).ok()?;
        match entries.get(index)? {
            Entry::Place(_) => return Some(index),
            Entry::File(_) => at += step,
        }
    }
}

impl Render for UsagesCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let viewport = window.viewport_size();
        let max_rows = (f32::from(viewport.height) * MAX_HEIGHT_SHARE / ROW_HEIGHT) as usize;
        let shown = self
            .entries
            .len()
            .min(MAX_VISIBLE_ROWS)
            .min(max_rows.max(3));
        let state = match &self.rows {
            None => Some(tr("Loading…")),
            Some(_) if self.entries.is_empty() => Some(tr("No matching places")),
            Some(_) => None,
        };
        let footer = self.rows.as_ref().map(|rows| count(&self.kind, rows));
        card(ui)
            // The keys of every list with a filter.
            .key_context("Picker")
            .w(px(CARD_WIDTH).min(viewport.width - px(WINDOW_MARGIN * 2.)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &SelectNextPage, _, cx| this.leap(PAGE, cx)))
            .on_action(cx.listener(|this, _: &SelectPreviousPage, _, cx| this.leap(-PAGE, cx)))
            .on_action(cx.listener(|this, _: &SelectFirst, _, cx| this.leap(isize::MIN, cx)))
            .on_action(cx.listener(|this, _: &SelectLast, _, cx| this.leap(isize::MAX, cx)))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .child(field(&self.input, ui).mb(px(4.)))
            .children(state.map(|state| note(ui).child(state)))
            .when(shown > 0, |card| {
                card.child(
                    uniform_list(
                        "usages",
                        self.entries.len(),
                        cx.processor(|this, range, _, cx| this.render_entries(range, cx)),
                    )
                    .track_scroll(self.scroll.clone())
                    .flex_none()
                    .h(px(ROW_HEIGHT * shown as f32)),
                )
            })
            .children(footer.map(|footer| note(ui).child(footer)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highlight_skips_the_names_of_files() {
        let entries = [
            Entry::File(0),
            Entry::Place(0),
            Entry::Place(1),
            Entry::File(2),
            Entry::Place(2),
        ];
        assert_eq!(place_from(&entries, 0, 1), Some(1));
        assert_eq!(place_from(&entries, 3, 1), Some(4));
        assert_eq!(place_from(&entries, 3, -1), Some(2));
        assert_eq!(place_from(&entries, 0, -1), None);
        assert_eq!(place_from(&entries, 5, 1), None);
        assert_eq!(place_from(&[], 0, 1), None);
    }
}
