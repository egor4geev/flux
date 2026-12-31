//! The list's looks: the head with what is done to all of them, the rows, the keys.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    Action, AnyElement, ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, Pixels,
    Point, Render, Window, anchored, deferred, div, point, px, uniform_list,
};

use crate::base::components::{self as ui, CheckState, RADIUS_SM};
use crate::base::icons::IconName;
use crate::base::popup::POPUP_GAP;
use crate::base::theme::{self, Theme, UiColors};
use crate::debug::BreakpointsList;
use crate::debug::actions::{
    EditBreakpoint, EnableBreakpoint, GoToBreakpoint, RemoveBreakpoint, ToggleBreakpoint,
};
use crate::debug::model::breakpoint_rows::BreakpointRow;
use crate::editor::breakpoints::sign;
use crate::i18n::{tr, trf, trn};

const HEAD: f32 = 42.;

const ROW: f32 = 28.;

/// A window narrower than this leaves no room in the head for the words of its buttons.
const NARROW: f32 = 480.;

const ROW_GROUP: &str = "breakpoint-row";

/// From the row's edge to its sign: the settings open under it.
const SIGN: f32 = 28.;

/// The sign of a breakpoint whose file is no more.
const PALE: f32 = 0.7;

impl BreakpointsList {
    /// Under the sign of a row, in the window.
    pub(in crate::debug::ui::breakpoints_list) fn row_corner(&self, index: usize) -> Point<Pixels> {
        let handle = &self.scroll.0.borrow().base_handle;
        let (bounds, offset) = (handle.bounds(), handle.offset());
        let bottom = px(ROW * (index + 1) as f32) + offset.y;
        point(
            bounds.left() + px(SIGN),
            bounds.top() + bottom + px(POPUP_GAP),
        )
    }

    fn render_head(&self, ui: UiColors, window: &Window, cx: &mut Context<Self>) -> Div {
        let narrow = self.compact || f32::from(window.viewport_size().width) < NARROW;
        let head = div()
            .flex_none()
            .h(px(HEAD))
            .pl(px(14.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap();
        let count = self.rows.len();
        if self.asks_to_clear {
            let question = trn(
                count,
                "Remove {n} breakpoint?",
                "Remove all {n} breakpoints?",
            );
            return head
                .child(div().flex_1().min_w_0().truncate().child(question))
                .child(
                    ui::text_button("breakpoints-keep", tr("Cancel"), false, ui)
                        .on_click(cx.listener(|this, _, _, cx| this.ask_to_clear(false, cx))),
                )
                .child(
                    ui::danger_button("breakpoints-clear", tr("Remove All"), true, ui)
                        .on_click(cx.listener(|this, _, _, cx| this.clear(cx))),
                );
        }
        let muted = self.debugger.read(cx).breakpoints().is_muted();
        let mute = div()
            .id("breakpoints-mute")
            .flex()
            .items_center()
            .gap(px(7.))
            .cursor_pointer()
            .text_size(px(12.5))
            .text_color(ui.text_soft)
            .child(tr("Mute All"))
            .child(ui::switch("breakpoints-mute-switch", muted, ui))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.change(|breakpoints| breakpoints.mute(!muted), cx)
            }));
        let mute = (count > 0 || muted).then_some(mute);
        let clear = (count > 0).then(|| {
            let button = match narrow {
                true => ui::icon_button("breakpoints-remove-all", IconName::Trash, ui)
                    .tooltip(ui::tooltip(tr("Remove All"), None)),
                false => ui::text_button("breakpoints-remove-all", tr("Remove All"), false, ui),
            };
            button.on_click(cx.listener(|this, _, _, cx| this.ask_to_clear(true, cx)))
        });
        if self.compact {
            return head.children(mute).child(div().flex_1()).children(clear);
        }
        head.child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr("Breakpoints")),
        )
        .when(count > 0, |head| {
            head.child(div().text_color(ui.text_muted).child(count.to_string()))
        })
        .child(div().flex_1())
        .children(mute)
        .children(clear)
    }

    fn render_rows(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let focused = self.focus.contains_focused(window, cx);
        uniform_list(
            "breakpoints",
            self.rows.len(),
            cx.processor(move |this, range: Range<usize>, _, cx| {
                range
                    .map(|index| this.render_row(index, focused, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.scroll.clone())
        .flex_1()
        .min_h_0()
        .mx_2()
        .into_any_element()
    }

    fn render_row(&self, index: usize, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let row = &self.rows[index];
        let BreakpointRow { id, enabled, .. } = *row;
        let muted = self.debugger.read(cx).breakpoints().is_muted();
        let missing = self.missing.contains(&row.path);
        let chosen = self.selected == Some(id);
        let pencil = ui::icon_button(("breakpoint-edit", index), IconName::Pencil, ui)
            .size(px(ROW - 4.))
            .when(!chosen, |button| {
                button
                    .opacity(0.)
                    .group_hover(ROW_GROUP, |button| button.opacity(1.))
            })
            .tooltip(ui::tooltip(
                tr("Breakpoint Settings"),
                ui::shortcut_for(&EditBreakpoint, cx),
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                let corner = this.row_corner(index);
                this.edit(index, corner, window, cx);
            }));
        div()
            .id(("breakpoint-row", index))
            .group(ROW_GROUP)
            .w_full()
            .h(px(ROW))
            .pl(px(7.))
            .pr(px(2.))
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap()
            .rounded(px(RADIUS_SM))
            .text_size(px(12.5))
            .map(|row| match (chosen, focused) {
                (true, true) => row.bg(ui.accent_soft),
                (true, false) => row.bg(ui.list_selected),
                (false, _) => row.hover(move |style| style.bg(ui.hover)),
            })
            .child(
                ui::small_checkbox(
                    ("breakpoint-enabled", index),
                    CheckState::from_bool(enabled),
                    ui,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.flip(id, cx);
                })),
            )
            .child(about_row(row, missing, muted, ui))
            .child(pencil)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.select(index, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    this.edit(index, event.position, window, cx);
                }),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    this.open(index, cx);
                }
            }))
            .into_any_element()
    }

    fn render_keys(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let actions: [(&dyn Action, &str); 3] = [
            (&GoToBreakpoint, tr("go to code")),
            (&EnableBreakpoint, tr("on or off")),
            (&RemoveBreakpoint, tr("remove")),
        ];
        let keys = actions.map(|(action, words)| {
            let keys = ui::shortcut_for(action, cx).unwrap_or_default();
            (keys, words)
        });
        let hints: Vec<(&str, &str)> = keys
            .iter()
            .map(|(keys, words)| (keys.as_ref(), *words))
            .collect();
        div()
            .flex_none()
            .px(px(14.))
            .py(px(8.))
            .border_t_1()
            .border_color(ui.divider)
            .overflow_hidden()
            .whitespace_nowrap()
            .child(ui::hint_bar(&hints, ui))
    }
}

/// The sign, the place and what is written in the breakpoint.
fn about_row(row: &BreakpointRow, missing: bool, muted: bool, ui: UiColors) -> Div {
    let small = |color| {
        div()
            .min_w_0()
            .truncate()
            .text_size(px(11.5))
            .text_color(color)
    };
    let words = match missing {
        true => small(ui.text_muted).child(tr("The file is gone")),
        false => small(ui.text_muted)
            .font_family(theme::code_font())
            .child(row.text.clone()),
    };
    // The sign of one that is off, or muted, is pale by itself.
    let pale_sign = missing && row.enabled && !muted;
    // It doesn't stop anything: its name is as quiet as what is written in it, and still read.
    let quiet = missing || !row.enabled;
    let line = || div().flex_1().min_w_0().flex().items_center().gap_2();
    let words = line()
        .when(quiet, |line| line.text_color(ui.text_muted))
        .child(div().flex_none().child(row.place.clone()))
        .when(!row.folder.is_empty(), |line| {
            line.child(small(ui.dim).flex_none().child(row.folder.clone()))
        })
        .child(words);
    line()
        .child(
            div()
                .flex_none()
                .when(pale_sign, |sign| sign.opacity(PALE))
                .child(sign(row.sign, muted, 1., ui)),
        )
        .child(words)
}

impl Render for BreakpointsList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .text_color(ui.foreground);
        let muted = self.debugger.read(cx).breakpoints().is_muted();
        let root = match self.compact && self.rows.is_empty() && !muted {
            true => root,
            false => root.child(self.render_head(ui, window, cx)),
        };
        let root = match self.rows.is_empty() {
            true => {
                let keys = ui::shortcut_for(&ToggleBreakpoint, cx).unwrap_or_default();
                let how = trf("Click left of a line’s number or press {0}.", &[&keys]);
                if self.compact {
                    let hint = div()
                        .px(px(10.))
                        .py(px(12.))
                        .line_height(px(18.))
                        .text_color(ui.text_muted)
                        .child(format!("{}. {how}", tr("No breakpoints yet")));
                    return self.with_keys(root.child(hint), cx);
                }
                root.child(
                    ui::empty_state(IconName::Dot, tr("No breakpoints yet"), how, ui)
                        .flex_1()
                        .px_4(),
                )
            }
            false => root
                .child(self.render_rows(window, cx))
                .children((!self.compact).then(|| self.render_keys(ui, cx))),
        };
        let settings = self.settings.as_ref().map(|open| {
            deferred(
                anchored()
                    .position(open.position)
                    .snap_to_window_with_margin(px(ui::GAP))
                    .child(open.view.clone()),
            )
            .with_priority(2)
        });
        self.with_keys(root, cx).children(settings)
    }
}
