use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, KeyDownEvent, ScrollHandle, SharedString, Stateful,
    Window, div, px,
};

use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::theme::{self, Theme};
use crate::base::{components as ui, settings};
use crate::frame::ui::appearance_settings::{
    AppearancePage, FontList, change_appearance, code_fonts, setting_row,
};
use crate::frame::ui::settings_view::Dismiss;
use crate::i18n::tr;

/// As many rows as show at once.
const LIST_HEIGHT: f32 = 232.;

const ROW_HEIGHT: f32 = 28.;

/// How far the list slides in from.
const LIST_RISE: f32 = 4.;

impl FontList {
    /// The row `family` is in; "Auto" for none and for a font that isn't installed.
    fn row_of(&self, family: Option<&str>) -> usize {
        family
            .and_then(|family| self.families.iter().position(|known| known == family))
            .map_or(0, |index| index + 1)
    }

    /// The font of a row; "Auto" is none.
    fn family(&self, row: usize) -> Option<SharedString> {
        self.families.get(row.checked_sub(1)?).cloned()
    }

    /// The row a key goes to, from the one it is at; `None` — not a key of the list.
    fn target(&self, key: &str) -> Option<usize> {
        let last = self.families.len();
        match key {
            "up" => Some(self.cursor.checked_sub(1).unwrap_or(last)),
            "down" => Some(if self.cursor == last {
                0
            } else {
                self.cursor + 1
            }),
            "home" => Some(0),
            "end" => Some(last),
            _ => None,
        }
    }
}

impl AppearancePage {
    /// The code's font: a button with the one in use, and its list under it while it is open.
    pub(in crate::frame::ui::appearance_settings) fn render_font_row(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let chosen = settings::appearance(cx).code_font;
        let open = self.fonts.is_some();
        let button = div()
            .id("code-font")
            .flex_none()
            .max_w_full()
            .min_w(px(180.))
            .h(px(30.))
            .px_2p5()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(if open {
                ui.focus_border
            } else {
                ui.input_border
            })
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .active(move |style| style.bg(ui.pressed))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                if this.fonts.is_some() {
                    this.close_fonts(window, cx);
                } else {
                    this.open_fonts(window, cx);
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(theme::code_font())
                    .child(Self::font_label(chosen.as_deref())),
            )
            .child(
                icon(
                    if open {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    },
                    ui.text_muted,
                )
                .size(px(14.)),
            );
        let row = setting_row(
            tr("Code font"),
            tr("The editor, the diffs and the terminal."),
            button,
            ui,
        );
        div()
            .flex()
            .flex_col()
            .child(row)
            .children(self.render_font_list(chosen.as_deref(), cx))
    }

    fn render_font_list(&self, chosen: Option<&str>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let fonts = self.fonts.as_ref()?;
        let ui = Theme::ui(cx);
        let current = fonts.row_of(chosen);
        let rows: Vec<Stateful<Div>> = (0..=fonts.families.len())
            .map(|row| self.font_choice(fonts, row, row == current, cx))
            .collect();
        let list = div()
            .id("code-fonts")
            .track_focus(&fonts.focus_handle)
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.close_fonts(window, cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.font_key(&event.keystroke.key, window, cx)
            }))
            .track_scroll(&fonts.scroll)
            .max_h(px(LIST_HEIGHT))
            .overflow_y_scroll()
            // The page stays where it is while the list scrolls.
            .occlude()
            .mx_3()
            .mb_3()
            .p_1()
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.input_border)
            .children(rows);
        Some(
            motion::Appear::slide(0., -LIST_RISE)
                .curve(motion::POP)
                .apply("code-fonts-appear", div().child(list))
                .into_any_element(),
        )
    }

    /// A font by its name, drawn with it.
    fn font_choice(
        &self,
        fonts: &FontList,
        row: usize,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let family = fonts.family(row);
        let label = match &family {
            Some(family) => div().font_family(family.clone()).child(family.clone()),
            None => div().child(tr("Auto")),
        };
        div()
            .id(("code-font-choice", row))
            .flex_none()
            .h(px(ROW_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .when(row == fonts.cursor, |choice| choice.bg(ui.list_selected))
            .when(row != fonts.cursor, |choice| {
                choice.hover(move |style| style.bg(ui.hover))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.choose_font(row, window, cx)
            }))
            .child(label.flex_1().min_w_0().truncate())
            .when(selected, |choice| {
                choice.child(icon(IconName::Check, ui.accent_text).size(px(14.)))
            })
    }

    fn open_fonts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut fonts = FontList {
            families: code_fonts(cx),
            cursor: 0,
            focus_handle: cx.focus_handle(),
            previous_focus: window.focused(cx),
            scroll: ScrollHandle::new(),
        };
        fonts.cursor = fonts.row_of(settings::appearance(cx).code_font.as_deref());
        fonts.scroll.scroll_to_item(fonts.cursor);
        window.focus(&fonts.focus_handle);
        self.fonts = Some(fonts);
        cx.notify();
    }

    fn close_fonts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(fonts) = self.fonts.take() {
            if let Some(previous) = fonts.previous_focus {
                window.focus(&previous);
            }
            cx.notify();
        }
    }

    /// Puts the font of `row` in use, in every window, and closes the list.
    fn choose_font(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let family = self.fonts.as_ref().and_then(|fonts| fonts.family(row));
        change_appearance(cx, |appearance| {
            appearance.code_font = family.map(|family| family.to_string());
        });
        self.close_fonts(window, cx);
    }

    fn font_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(fonts) = &mut self.fonts else {
            return;
        };
        if key == "enter" {
            let row = fonts.cursor;
            self.choose_font(row, window, cx);
        } else if let Some(row) = fonts.target(key) {
            fonts.cursor = row;
            fonts.scroll.scroll_to_item(row);
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
}
