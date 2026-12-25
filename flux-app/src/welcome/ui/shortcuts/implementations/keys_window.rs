use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent,
    Render, ScrollHandle, SharedString, Window, div, px, relative,
};

use crate::base::components::{self as ui, RADIUS_LG, RADIUS_XL};
use crate::base::icons::{IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::welcome::ui::shortcuts::{KeysWindow, found};
use crate::workspace::Workspace;

const WIDTH: f32 = 720.;
const HEIGHT: f32 = 680.;
const HEADER: f32 = 46.;
const SEARCH_WIDTH: f32 = 240.;
const ROW: f32 = 44.;

/// Help → Keyboard Shortcuts in a project's window; once more closes it.
pub(crate) fn open_keys(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.toggle_dialog(window, cx, KeysWindow::new);
}

impl EventEmitter<DismissEvent> for KeysWindow {}

impl Focusable for KeysWindow {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl KeysWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextInput::new(tr("Find an action or a key"), cx));
        let changed = cx.subscribe_in(&query, window, |this, _, event, _, cx| match event {
            InputEvent::Changed => {
                this.scroll.set_offset(gpui::point(px(0.), px(0.)));
                cx.notify();
            }
        });
        Self {
            query,
            scroll: ScrollHandle::new(),
            _query_changed: changed,
        }
    }

    fn render_header(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .h(px(HEADER))
            .px_4()
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded_t(px(RADIUS_XL))
            .bg(ui.island)
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Keyboard, ui.text_muted).size(px(17.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Keyboard Shortcuts")),
            )
            .child(
                div()
                    .w(px(SEARCH_WIDTH))
                    .max_w(relative(0.5))
                    .child(self.query.clone()),
            )
            .child(
                ui::icon_button("close-keys", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), None))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
    }
}

/// A section: its title, then its commands on a card.
fn section(
    title: &'static str,
    rows: Vec<(&'static str, SharedString)>,
    ui: UiColors,
) -> impl IntoElement {
    let rows = rows.into_iter().enumerate().map(|(index, (label, keys))| {
        div()
            .min_h(px(ROW))
            .px(px(14.))
            .flex()
            .items_center()
            .gap_3()
            .when(index > 0, |row| row.border_t_1().border_color(ui.divider))
            .child(div().flex_1().min_w_0().child(label))
            .child(key_cap(keys, ui))
    });
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap_2()
        .child(ui::section_label(title, ui))
        .child(
            div()
                .rounded(px(RADIUS_LG))
                .border_1()
                .border_color(ui.divider)
                .bg(ui.island)
                .children(rows),
        )
}

/// The whole shortcut on one cap.
fn key_cap(keys: SharedString, ui: UiColors) -> impl IntoElement {
    div()
        .flex_none()
        .h(px(22.))
        .px_2()
        .flex()
        .items_center()
        .rounded(px(ui::RADIUS_XS))
        .bg(ui.keycap)
        .border_1()
        .border_b_2()
        .border_color(ui.keycap_border)
        .text_size(px(theme::TEXT_SM))
        .child(keys)
}

impl Render for KeysWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let sections = found(&self.query.read(cx).text(), cx);
        let room = window.viewport_size().width - px(ui::GAP * 4.);
        let body = div()
            .id("keys")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .gap(px(26.))
            .px(px(28.))
            .py(px(26.));
        let body = if sections.is_empty() {
            body.child(
                ui::empty_state(
                    IconName::Keyboard,
                    tr("Nothing found"),
                    tr("Try another word."),
                    ui,
                )
                .flex_1(),
            )
        } else {
            body.children(
                sections
                    .into_iter()
                    .map(|(title, rows)| section(title, rows, ui)),
            )
        };
        ui::window(ui)
            .w(px(WIDTH).min(room))
            .h(px(ui::dialog_height(HEIGHT, window)))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(DismissEvent);
                }
            }))
            .child(self.render_header(ui, cx))
            .child(body)
    }
}
