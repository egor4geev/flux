use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, EventEmitter, FocusHandle, Focusable,
    FontWeight, Render, SharedString, Stateful, Window, div, px,
};

use crate::ui::composer::{MenuEntry, MenuPick, MenuRow, PickerMenu};
use flux_base::components as ui;
use flux_base::context_menu::{Cancel, Confirm, SelectNext, SelectPrevious};
use flux_base::icons::{IconName, glyph, icon};
use flux_base::popup;
use flux_base::theme::{self, Theme, UiColors};

const PADDING: f32 = 6.;
const ROW_HEIGHT: f32 = 30.;
const ICON: f32 = 15.;

impl EventEmitter<DismissEvent> for PickerMenu {}
impl EventEmitter<MenuPick> for PickerMenu {}

impl PickerMenu {
    pub(in crate::ui::composer) fn new(width: f32, cx: &mut Context<Self>) -> Self {
        Self {
            title: None,
            rows: Vec::new(),
            width,
            max_height: f32::MAX,
            selected: None,
            focus_handle: cx.focus_handle(),
        }
    }

    pub(in crate::ui::composer) fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub(in crate::ui::composer) fn heading(mut self, text: impl Into<SharedString>) -> Self {
        self.rows.push(MenuRow::Heading(text.into()));
        self
    }

    pub(in crate::ui::composer) fn entry(mut self, entry: MenuEntry) -> Self {
        self.rows.push(MenuRow::Entry(entry));
        self
    }

    pub(in crate::ui::composer) fn separator(mut self) -> Self {
        self.rows.push(MenuRow::Separator);
        self
    }

    pub(in crate::ui::composer) fn note(mut self, text: impl Into<SharedString>) -> Self {
        self.rows.push(MenuRow::Note(text.into()));
        self
    }

    fn enabled(&self, index: usize) -> bool {
        matches!(self.rows.get(index), Some(MenuRow::Entry(entry)) if entry.enabled)
    }

    /// ↓ and ↑ go round the choices; the first press lands on the first or the last one.
    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.rows.len();
        let start = match (self.selected, forward) {
            (Some(selected), _) => selected,
            (None, true) => count.saturating_sub(1),
            (None, false) => 0,
        };
        self.selected = (1..=count)
            .map(|step| match forward {
                true => (start + step) % count,
                false => (start + count - step) % count,
            })
            .find(|index| self.enabled(*index));
        cx.notify();
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(MenuRow::Entry(entry)) = self.rows.get(index)
            && entry.enabled
        {
            cx.emit(entry.pick.clone());
        }
    }

    fn render_row(
        &self,
        index: usize,
        row: &MenuRow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match row {
            MenuRow::Heading(text) => div()
                .px(px(8.))
                .pt(px(5.))
                .pb(px(3.))
                .text_size(px(theme::TEXT_XS))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.text_muted)
                .child(text.clone())
                .into_any_element(),
            MenuRow::Note(text) => div()
                .px(px(8.))
                .pt(px(3.))
                .pb(px(4.))
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(text.clone())
                .into_any_element(),
            MenuRow::Separator => ui::divider(ui).mx(px(6.)).my(px(4.)).into_any_element(),
            MenuRow::Entry(entry) => self
                .render_entry(index, entry, ui)
                .when(entry.enabled, |row| {
                    row.on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(index, cx)),
                    )
                })
                .into_any_element(),
        }
    }

    fn render_entry(&self, index: usize, entry: &MenuEntry, ui: UiColors) -> Stateful<gpui::Div> {
        let selected = entry.enabled && self.selected == Some(index);
        let color = match (entry.enabled, entry.danger) {
            (false, _) => ui.text_disabled,
            (true, true) => ui.error,
            (true, false) if entry.detail.is_some() || selected => ui.foreground,
            (true, false) => ui.text_soft,
        };
        let label = div()
            .min_w_0()
            .flex()
            .items_baseline()
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(entry.detail.is_some(), |label| {
                        label.font_weight(FontWeight::MEDIUM)
                    })
                    .child(entry.label.clone()),
            )
            .children(entry.note.clone().map(|note| {
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(note)
            }));
        let detail = entry.detail.clone().map(|detail| {
            div()
                .text_size(px(theme::TEXT_SM))
                .line_height(px(16.))
                .text_color(ui.text_muted)
                .child(detail)
        });
        div()
            .id(("claude-picker-row", index))
            .min_h(px(ROW_HEIGHT))
            .px(px(8.))
            .py(px(if entry.detail.is_some() { 6. } else { 3. }))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(9.))
            .rounded(px(ui::RADIUS_POPUP - PADDING))
            .text_color(color)
            .when(selected, |row| row.bg(ui.pressed))
            .when(entry.enabled, |row| {
                row.cursor_pointer()
                    .hover(move |style| style.bg(ui.pressed))
            })
            .children(entry.glyph.map(|(name, color)| glyph(name, color, ICON)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(label)
                    .children(detail),
            )
            .children(entry.keys.clone().map(|keys| ui::keys(&keys, ui)))
            .when(entry.checked, |row| {
                row.child(
                    icon(IconName::Check, ui.accent_text)
                        .flex_none()
                        .size(px(ICON)),
                )
            })
    }
}

impl Focusable for PickerMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PickerMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let title = self.title.clone().map(|title| {
            div()
                .flex_none()
                .px(px(8.))
                .pt(px(6.))
                .pb(px(5.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title)
        });
        let rows: Vec<AnyElement> = self
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| self.render_row(index, row, ui, cx))
            .collect();
        popup::panel(ui)
            .key_context("ContextMenu")
            .track_focus(&self.focus_handle)
            .occlude()
            .w(px(self.width))
            .max_h(px(self.max_height))
            .p(px(PADDING))
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Confirm, _, cx| {
                if let Some(selected) = this.selected {
                    this.pick(selected, cx)
                }
            }))
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(DismissEvent)))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .children(title)
            .child(
                div()
                    .id("claude-picker-rows")
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(rows),
            )
    }
}
