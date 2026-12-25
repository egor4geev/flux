use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight,
    KeyDownEvent, Render, ScrollHandle, SharedString, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_SM, RADIUS_XS};
use crate::base::icons::{IconName, icon, icon_at};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::ui::launchpad::{ChoiceMenu, ChoiceRow, Choose};
use crate::i18n::tr;

const WIDTH: f32 = 280.;

/// The hover group of a row: the mark of a tool off the strips shows under the pointer.
const ROW: &str = "choice-row";

impl EventEmitter<DismissEvent> for ChoiceMenu {}

impl Focusable for ChoiceMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// The row after `selected`, or before it, around the ends; without one, from the edge.
fn step(selected: Option<usize>, count: usize, forward: bool) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(match (selected.filter(|row| *row < count), forward) {
        (None, true) => 0,
        (None, false) => count - 1,
        (Some(row), true) => (row + 1) % count,
        (Some(row), false) => (row + count - 1) % count,
    })
}

impl ChoiceMenu {
    pub fn new(
        title: impl Into<SharedString>,
        rows: impl Fn(&App) -> Vec<ChoiceRow> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            title: title.into(),
            rows: Rc::new(rows),
            selected: None,
            scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
        }
    }

    /// A switch runs at once and the menu stays; anything else runs with the menu gone and the
    /// keyboard back where it was.
    fn choose(&mut self, row: &ChoiceRow, window: &mut Window, cx: &mut Context<Self>) {
        if !row.stays {
            cx.emit(DismissEvent);
        }
        self.run(row.choose.clone(), window, cx);
    }

    fn run(&mut self, choose: Choose, window: &mut Window, cx: &mut Context<Self>) {
        // After this menu's own update: the choice may read the window that holds it.
        let this = cx.weak_entity();
        window.defer(cx, move |window, cx| {
            choose(window, cx);
            this.update(cx, |_, cx| cx.notify()).ok();
        });
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let rows = (self.rows)(cx);
        match event.keystroke.key.as_str() {
            "escape" => cx.emit(DismissEvent),
            key @ ("down" | "up") => {
                self.selected = step(self.selected, rows.len(), key == "down");
                if let Some(selected) = self.selected {
                    self.scroll.scroll_to_item(selected);
                }
                cx.notify();
            }
            "enter" => {
                if let Some(row) = self.selected.and_then(|row| rows.get(row)) {
                    self.choose(row, window, cx);
                }
            }
            "space" => match self.selected.and_then(|row| rows.get(row)) {
                Some(ChoiceRow {
                    pinned: Some((_, toggle)),
                    ..
                }) => self.run(toggle.clone(), window, cx),
                Some(row) => self.choose(row, window, cx),
                None => return,
            },
            _ => return,
        }
        cx.stop_propagation();
    }

    fn render_row(
        &self,
        index: usize,
        row: ChoiceRow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.selected == Some(index);
        let pinned = row.pinned.clone();
        let line =
            div()
                .id(("choice", index))
                .group(ROW)
                .flex_none()
                .h(px(30.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(RADIUS_SM))
                .cursor_pointer()
                .text_color(ui.foreground)
                .when(selected, |line| line.bg(ui.hover))
                .when(!selected, |line| {
                    line.hover(move |style| style.bg(ui.hover))
                })
                .active(move |style| style.bg(ui.pressed))
                .when_some(row.checked, |line, checked| {
                    line.child(div().flex_none().w(px(15.)).children(
                        checked.then(|| icon(IconName::Check, ui.accent_text).size(px(15.))),
                    ))
                })
                .children(
                    row.icon
                        .clone()
                        .map(|path| icon_at(path, ui.text_muted).size(px(15.))),
                )
                .child(div().flex_1().min_w_0().truncate().child(row.label.clone()))
                .children(row.keys.as_ref().map(|keys| ui::keys(keys, ui)))
                .children(pinned.map(|(on, toggle)| self.render_mark(on, toggle, ui, cx)));
        let divided = row.divided;
        div()
            .flex_none()
            .when(divided, |block| {
                block.child(ui::divider(ui).mx_1().my(px(5.)))
            })
            .child(
                line.on_click(
                    cx.listener(move |this, _, window, cx| this.choose(&row, window, cx)),
                ),
            )
            .into_any_element()
    }

    /// The mark at the end of a tool's row: it is on a strip; a click takes it off or puts it there.
    fn render_mark(
        &self,
        on: bool,
        toggle: Choose,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let color = if on {
            ui.accent_text
        } else {
            gpui::transparent_black()
        };
        div()
            .id("mark")
            .flex_none()
            .size(px(22.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_XS))
            .hover(move |style| style.bg(ui.pressed))
            .tooltip(ui::tooltip(
                if on {
                    tr("Hide from the Strip")
                } else {
                    tr("Show on the Strip")
                },
                None,
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.run(toggle.clone(), window, cx)
            }))
            .child(
                icon(IconName::Check, color)
                    .size(px(14.))
                    .when(!on, |mark| {
                        mark.group_hover(ROW, move |style| style.text_color(ui.dim))
                    }),
            )
    }
}

impl Render for ChoiceMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let rows = (self.rows)(cx);
        let rows: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| self.render_row(index, row, ui, cx))
            .collect();
        let room = window.viewport_size().height - px(ui::TITLE_BAR_HEIGHT * 2.);
        ui::popover(ui)
            .track_focus(&self.focus_handle)
            .w(px(WIDTH))
            .p(px(6.))
            .text_size(px(theme::TEXT_MD))
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(
                div()
                    .px_2()
                    .pt_1()
                    .pb_1p5()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.text_muted)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .id("choices")
                    .flex()
                    .flex_col()
                    .max_h(room)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn the_keyboard_goes_around_the_rows() {
        assert_eq!(step(None, 3, true), Some(0));
        assert_eq!(step(None, 3, false), Some(2));
        assert_eq!(step(Some(2), 3, true), Some(0));
        assert_eq!(step(Some(0), 3, false), Some(2));
        // The list got shorter meanwhile.
        assert_eq!(step(Some(7), 3, true), Some(0));
        assert_eq!(step(None, 0, true), None);
    }
}
