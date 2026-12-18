use gpui::prelude::*;
use gpui::{Entity, FontWeight, IntoElement, SharedString, div, px};

use crate::base::components::RADIUS_SM;
use crate::base::input::TextInput;
use crate::base::theme::{self, UiColors};
use crate::flows::ui::editor;

pub(in crate::flows::ui::inspector) fn insp_section(ui: UiColors) -> gpui::Div {
    div()
        .p_3()
        .border_b_1()
        .border_color(ui.divider)
        .flex()
        .flex_col()
        .gap_2()
}

pub(in crate::flows::ui::inspector) fn insp_field(
    label: &'static str,
    input: Entity<TextInput>,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(label),
        )
        .child(div().w_full().flex().flex_col().child(input))
}

pub(in crate::flows::ui::inspector) fn readonly_kv(
    label: &'static str,
    value: &str,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .text_size(px(theme::TEXT_XS))
        .child(div().text_color(ui.text_muted).child(label))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_right()
                .font_family(theme::code_font())
                .text_color(ui.foreground)
                .child(value.to_string()),
        )
}

pub(in crate::flows::ui::inspector) fn json_box(json: &str, ui: UiColors) -> impl IntoElement {
    div()
        .p_2p5()
        .rounded(px(RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .border_color(ui.divider)
        .font_family(theme::code_font())
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(ui.foreground)
        .child(json.to_string())
}

pub(in crate::flows::ui::inspector) fn chip_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded(px(RADIUS_SM))
        .border_1()
        .text_size(px(theme::TEXT_XS))
        .cursor_pointer()
        .when(active, |el| {
            el.border_color(UiColors::tint(ui.accent, 0.50))
                .bg(ui.accent_soft)
                .text_color(ui.accent_text)
                .font_weight(FontWeight::MEDIUM)
        })
        .when(!active, |el| {
            el.border_color(ui.input_border)
                .bg(ui.input_background)
                .text_color(ui.text_muted)
                .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
        })
        .child(label.into())
}

pub(in crate::flows::ui::inspector) fn render_param_field(
    id: (&'static str, usize),
    param: &editor::ParamEditorField,
    ui: UiColors,
    on_focus_click: impl Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let label = if param.required {
        format!("{} *", param.name)
    } else {
        param.name.clone()
    };
    let desc = if param.description.chars().count() > 110 {
        let mut s: String = param.description.chars().take(109).collect();
        s.push('…');
        s
    } else {
        param.description.clone()
    };
    div()
        .id(id)
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .on_mouse_down(gpui::MouseButton::Left, on_focus_click)
        .child(
            div().flex().items_center().justify_between().gap_1().child(
                div()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_XS))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.foreground)
                    .child(label),
            ),
        )
        .child(div().w_full().flex().flex_col().child(param.input.clone()))
        .when(!desc.is_empty(), |col| {
            col.child(div().text_size(px(10.5)).text_color(ui.dim).child(desc))
        })
}
