use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, Focusable, FontWeight, SharedString, Stateful,
    WeakEntity, div, px,
};

use crate::ui::editor::{FlowsView, ParamEditorField};
use flux_base::components as ui;
use flux_base::input::TextInput;
use flux_base::prompt_input::PromptInput;
use flux_base::theme::{self, UiColors};

/// A part of the inspector with its title; a line parts it from the one before.
pub(in crate::ui) fn insp_section(title: impl Into<SharedString>, ui: UiColors) -> Div {
    insp_group(ui).child(insp_title(title))
}

/// A part of the inspector without a title.
pub(in crate::ui) fn insp_group(ui: UiColors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .mt(px(14.))
        .pt(px(12.))
        .border_t_1()
        .border_color(ui.divider)
}

pub(in crate::ui) fn insp_title(title: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(theme::TEXT_SM + 0.5))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.into())
}

/// The name over a field or a row of options.
pub(in crate::ui) fn insp_label(label: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .child(label.into())
}

/// A quiet sentence about the fields around it.
pub(in crate::ui) fn insp_hint(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .text_size(px(11.5))
        .line_height(px(16.))
        .text_color(ui.text_muted)
        .child(text.into())
}

/// A field of several lines in a frame, which a click anywhere puts the caret into.
pub(in crate::ui) fn insp_area(
    input: &Entity<PromptInput>,
    min_height: f32,
    ui: UiColors,
    cx: &App,
) -> Stateful<Div> {
    div()
        .id(("insp-area", input.entity_id()))
        .track_focus(&input.focus_handle(cx))
        .min_h(px(min_height))
        .p(px(9.))
        .flex()
        .flex_col()
        .rounded(px(ui::RADIUS_SM))
        .border_1()
        .border_color(ui.input_border)
        .focus(move |style| style.border_color(ui.accent))
        .bg(ui.input_background)
        .cursor_text()
        .child(input.clone())
}

pub(in crate::ui) fn insp_field(
    label: impl Into<SharedString>,
    input: Entity<TextInput>,
    ui: UiColors,
) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(insp_label(label, ui))
        .child(input)
}

/// Two short fields side by side.
pub(in crate::ui) fn insp_pair(first: impl IntoElement, second: impl IntoElement) -> Div {
    div()
        .flex()
        .items_end()
        .gap(px(9.))
        .child(first)
        .child(second)
}

/// An input with a button after it.
pub(in crate::ui) fn insp_input_row(input: Entity<TextInput>, button: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(7.))
        .child(div().flex_1().min_w_0().flex().flex_col().child(input))
        .child(button)
}

pub(in crate::ui::inspector) fn readonly_kv(label: &'static str, value: &str, ui: UiColors) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .child(insp_label(label, ui).flex_none())
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM + 0.5))
                .child(value.to_string()),
        )
}

pub(in crate::ui::inspector) fn json_box(json: &str, ui: UiColors) -> Div {
    div()
        .p(px(9.))
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .border_color(ui.input_border)
        .font_family(theme::code_font())
        .text_size(px(11.))
        .line_height(px(16.))
        .child(json.to_string())
}

/// A choice in a row of them.
pub(in crate::ui) fn chip_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .min_h(px(26.))
        .max_w_full()
        .px(px(9.))
        .flex()
        .items_center()
        .rounded(px(7.))
        .border_1()
        .text_size(px(theme::TEXT_SM))
        .cursor_pointer()
        .when(active, |chip| {
            chip.border_color(UiColors::tint(ui.accent, 0.55))
                .bg(ui.accent_soft)
                .text_color(ui.accent_text)
        })
        .when(!active, |chip| {
            chip.border_color(ui.input_border)
                .text_color(ui.text_soft)
                .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        })
        .child(div().min_w_0().truncate().child(label.into()))
}

/// One of several values: `items` are the values with their names and whether each is chosen; a
/// click calls `choose` and saves the form's edit.
pub(in crate::ui) fn insp_options<T: 'static>(
    id: &'static str,
    label: Option<&'static str>,
    items: impl IntoIterator<Item = (T, String, bool)>,
    ui: UiColors,
    cx: &mut Context<FlowsView>,
    choose: impl Fn(&mut FlowsView, &T, &mut Context<FlowsView>) + 'static,
) -> Div {
    let choose = Rc::new(choose);
    let chips: Vec<AnyElement> = items
        .into_iter()
        .enumerate()
        .map(|(index, (value, name, active))| {
            let choose = choose.clone();
            chip_button((id, index), name, active, ui)
                .on_click(cx.listener(move |this, _, _, cx| {
                    choose(this, &value, cx);
                    this.on_form_edited(cx);
                }))
                .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .children(label.map(|label| insp_label(label, ui)))
        .child(div().flex().flex_wrap().gap(px(5.)).children(chips))
}

/// A yes or no, with what it means under its name; a click calls `set` and saves the form's edit.
pub(in crate::ui::inspector) fn insp_toggle(
    id: &'static str,
    label: &'static str,
    hint: Option<&'static str>,
    on: bool,
    ui: UiColors,
    cx: &mut Context<FlowsView>,
    set: impl Fn(&mut FlowsView, bool) + 'static,
) -> Div {
    let toggle = ui::switch(id, on, ui).on_click(cx.listener(move |this, _, _, cx| {
        set(this, !on);
        this.on_form_edited(cx);
    }));
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM + 0.5))
                        .line_height(px(17.))
                        .child(label),
                )
                .children(hint.map(|hint| insp_hint(hint, ui))),
        )
        .child(div().flex_none().child(toggle))
}

/// The variables a text can hold: a click calls `use_var`.
pub(in crate::ui::inspector) fn insp_vars(
    id: &'static str,
    vars: impl IntoIterator<Item = String>,
    hint: &'static str,
    ui: UiColors,
    cx: &mut Context<FlowsView>,
    use_var: impl Fn(&mut FlowsView, &str, &mut Context<FlowsView>) + 'static,
) -> Div {
    let use_var = Rc::new(use_var);
    let chips: Vec<AnyElement> = vars
        .into_iter()
        .enumerate()
        .map(|(index, var)| {
            let use_var = use_var.clone();
            let text = var.clone();
            div()
                .id((id, index))
                .px(px(6.))
                .py(px(2.))
                .rounded(px(ui::RADIUS_XS))
                .bg(UiColors::tint(ui.accent, 0.10))
                .font_family(theme::code_font())
                .text_size(px(10.5))
                .text_color(ui.accent_text)
                .cursor_pointer()
                .hover(move |style| style.bg(UiColors::tint(ui.accent, 0.22)))
                .tooltip(ui::tooltip(hint, None))
                .child(text)
                .on_click(cx.listener(move |this, _, _, cx| use_var(this, &var, cx)))
                .into_any_element()
        })
        .collect();
    div().flex().flex_wrap().gap(px(5.)).children(chips)
}

/// Adds `var` to the end of what `input` holds, after a space when `spaced`.
pub(in crate::ui::inspector) fn append_text(
    input: &Entity<TextInput>,
    var: &str,
    spaced: bool,
    cx: &mut Context<FlowsView>,
) {
    input.update(cx, |input, cx| {
        let mut text = input.text();
        if spaced && !text.is_empty() && !text.ends_with(' ') {
            text.push(' ');
        }
        text.push_str(var);
        input.set_text(&text, cx);
    });
}

/// A field of a plugin's trigger or action, by its schema.
pub(in crate::ui::inspector) fn insp_param(
    id: (&'static str, usize),
    param: &ParamEditorField,
    ui: UiColors,
    view: WeakEntity<FlowsView>,
    focused: impl Fn(&mut FlowsView, usize) + 'static,
) -> Stateful<Div> {
    let mut about: String = param.description.chars().take(110).collect();
    if about.len() < param.description.len() {
        about.push('…');
    }
    let index = id.1;
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap(px(5.))
        .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
            let _ = view.update(cx, |this, cx| {
                focused(this, index);
                cx.notify();
            });
        })
        .child(
            insp_label(param.name.clone(), ui)
                .flex()
                .gap(px(3.))
                .when(param.required, |label| {
                    label.child(div().text_color(ui.accent_text).child("*"))
                }),
        )
        .child(param.input.clone())
        .when(!about.is_empty(), |field| field.child(insp_hint(about, ui)))
}
