use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, Div, FontWeight, MouseMoveEvent, Render, SharedString, Stateful, Window,
    div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::picker::FOOTER_HEIGHT;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::search::ui::quick_switch::{Level, QuickSwitch, Row, level_title};

const WIDTH: f32 = 380.;

const HEADER_HEIGHT: f32 = 40.;

const ROW_HEIGHT: f32 = 32.;

const ROW_RADIUS: f32 = 7.;

const PADDING: f32 = 6.;

/// The rows a level shows without scrolling, and the share of the window's height they may take.
const MAX_VISIBLE_ROWS: f32 = 12.;

const ROWS_SHARE: f32 = 0.56;

/// What stays free at the sides of a narrow window.
const SIDE_MARGIN: f32 = 16.;

impl Render for QuickSwitch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let viewport = window.viewport_size();
        let items: Vec<_> = self
            .rows(cx)
            .into_iter()
            .enumerate()
            .map(|(index, row)| self.render_row(index, row, cx))
            .collect();
        let empty = items.is_empty().then(|| {
            div()
                .h(px(ROW_HEIGHT))
                .px_2()
                .flex()
                .items_center()
                .text_color(ui.dim)
                .child(tr("No sets of icons: their plugins are turned off"))
        });
        // On a level ← takes the place of ↑↓ (the lists are short): the hints fit in Russian too.
        let hints: &[(&str, &str)] = match self.level {
            Level::Root => &[
                ("↑↓", tr("navigate")),
                ("↵", tr("choose")),
                ("esc", tr("close")),
            ],
            _ => &[("↵", tr("choose")), ("← esc", tr("back"))],
        };
        let rows_height =
            (f32::from(viewport.height) * ROWS_SHARE).min(ROW_HEIGHT * MAX_VISIBLE_ROWS);
        ui::window(ui)
            .key_context("QuickSwitch")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::open))
            .on_action(cx.listener(Self::back))
            .on_action(cx.listener(Self::dismiss))
            .on_key_down(cx.listener(Self::key_down))
            .w(px(WIDTH.min(f32::from(viewport.width) - 2. * SIDE_MARGIN)))
            .child(self.render_header(ui, cx))
            .child(
                div()
                    .id("quick-switch-rows")
                    .max_h(px(rows_height))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .flex()
                    .flex_col()
                    .px(px(PADDING))
                    .children(items)
                    .children(empty),
            )
            .child(ui::divider(ui).mt(px(PADDING)))
            .child(
                div()
                    .flex_none()
                    .h(px(FOOTER_HEIGHT))
                    .px_4()
                    .flex()
                    .items_center()
                    .child(ui::hint_bar(hints, ui)),
            )
    }
}

impl QuickSwitch {
    fn render_header(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let root = self.level == Level::Root;
        let title: SharedString = match root {
            true => tr("Quick Switch").into(),
            false => level_title(self.level).into(),
        };
        div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .px(px(14.))
            .flex()
            .items_center()
            .gap_1()
            .when(!root, |header| {
                header.child(
                    ui::icon_button("quick-switch-back", IconName::ChevronLeft, ui)
                        .ml(px(-8.))
                        .tooltip(ui::tooltip(tr("Back"), Some("←".into())))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.go_back(cx))),
                )
            })
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
    }

    fn render_row(&self, index: usize, row: Row, cx: &mut Context<Self>) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let root = self.level == Level::Root;
        let small = |text: SharedString| {
            div()
                .flex_none()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(text)
        };
        div()
            .id(("quick-switch-row", index))
            .flex_none()
            .h(px(ROW_HEIGHT))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(ROW_RADIUS))
            .whitespace_nowrap()
            .cursor_pointer()
            .when(index == self.selected, |item| item.bg(ui.list_selected))
            .on_mouse_move(
                cx.listener(move |this, _: &MouseMoveEvent, _, cx| this.hover(index, cx)),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.selected = index;
                this.choose(index, cx);
            }))
            // The number a digit picks.
            .child(
                small(match index < 9 {
                    true => (index + 1).to_string().into(),
                    false => SharedString::default(),
                })
                .w(px(12.)),
            )
            .children(
                row.icon
                    .map(|name| icon(name, ui.text_muted).flex_none().size(px(15.))),
            )
            .child(div().flex_1().min_w_0().truncate().child(row.label))
            .children(
                row.samples
                    .iter()
                    .map(|sample| sample.render().size(px(15.))),
            )
            .children(row.swatch.map(|colors| {
                div()
                    .flex_none()
                    .flex()
                    .p(px(1.))
                    .rounded(px(5.))
                    .bg(ui.elevated_border)
                    .children(colors.into_iter().enumerate().map(|(place, color)| {
                        div()
                            .w(px(12.))
                            .h(px(13.))
                            .bg(color)
                            .when(place == 0, |part| part.rounded_l(px(4.)))
                            .when(place == 2, |part| part.rounded_r(px(4.)))
                    }))
            }))
            .children(
                row.detail
                    .map(|detail| small(detail).max_w(px(150.)).truncate()),
            )
            .map(|item| match root {
                true => item.child(icon(IconName::ChevronRight, ui.text_muted).size(px(12.))),
                false => item.child(div().flex_none().w(px(15.)).when(row.checked, |mark| {
                    mark.child(icon(IconName::Check, ui.accent_text).size(px(15.)))
                })),
            })
    }
}
