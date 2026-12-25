//! Buttons drawn as one control (API 0.12): segments, chips, the sections of a window.

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{ButtonSpec, Element, ElementKind, Look};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, IntoElement, Stateful, canvas, div, px,
};

use crate::base::components as ui;
use crate::base::icons::plugin_icon;
use crate::base::theme::{Theme, UiColors};
use crate::model::view::single_line;
use crate::ui::view::{PluginView, Walk};

impl PluginView {
    /// The buttons of `element` as parts of one control; `stretched` — segments take the width of
    /// their strip.
    pub(in crate::ui::view) fn render_choice(
        &self,
        walk: &mut Walk,
        element: &Element,
        look: Look,
        stretched: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let mut buttons = Vec::new();
        for &child in &element.children {
            let Some(child) = walk.enter(child as usize) else {
                continue;
            };
            walk.leave();
            if let ElementKind::Button(spec) = &child.kind {
                buttons.push((child.id.as_str(), spec));
            }
        }
        match look {
            Look::Segments => self.render_segments(&element.id, &buttons, stretched, ui, cx),
            Look::Chips => div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(2.))
                .children(
                    buttons
                        .iter()
                        .map(|(id, spec)| self.render_chip(id, spec, false, ui, cx)),
                )
                .into_any_element(),
            _ => div()
                .w_full()
                .flex()
                .flex_col()
                .children(
                    buttons
                        .iter()
                        .map(|(id, spec)| self.render_section(id, spec, ui, cx)),
                )
                .into_any_element(),
        }
    }

    fn render_segments(
        &self,
        id: &str,
        buttons: &[(&str, &ButtonSpec)],
        stretched: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(places) = self.segments.get(id) else {
            return div().into_any_element();
        };
        let chosen = buttons.iter().position(|(_, spec)| spec.primary);
        let parts = buttons.iter().enumerate().map(|(at, (id, spec))| {
            let on = chosen == Some(at);
            let color = if on { ui.foreground } else { ui.text_muted };
            self.choice_part(id, spec, 14., color, ui, cx)
                .h(px(24.))
                .px(px(11.))
                .justify_center()
                .rounded(px(ui::RADIUS_SM))
                .when(stretched, |part| part.flex_1().min_w_0())
                .when(on, |part| part.font_weight(FontWeight::MEDIUM))
                .when(!on, |part| {
                    part.hover(move |style| style.text_color(ui.foreground))
                })
                .child(places.measure(at))
        });
        div()
            .id(ElementId::Name(format!("plugin-segments-{id}").into()))
            .relative()
            .max_w_full()
            .flex()
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(ui::RADIUS_SM + 2.))
            .bg(ui.pressed)
            .map(|control| match stretched {
                true => control.w_full(),
                false => control.flex_none(),
            })
            .child(places.measure_origin())
            .children(places.raised_pill(chosen, "pill", ui))
            .children(parts)
            .into_any_element()
    }

    /// A small filter; an icon alone — a button beside them. One that stands alone (a button of
    /// `Look::Chips`) is `framed`, as the buttons of its strip.
    pub(in crate::ui::view) fn render_chip(
        &self,
        id: &str,
        spec: &ButtonSpec,
        framed: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = spec.primary;
        let color = if on { ui.accent_text } else { ui.text_soft };
        self.choice_part(id, spec, 14., color, ui, cx)
            .h(px(25.))
            .px(px(if spec.label.is_some() { 9. } else { 6. }))
            .rounded(px(ui::RADIUS_SM))
            .when(framed, |chip| {
                let border = match on {
                    true => UiColors::tint(ui.accent, 0.32),
                    false => ui.input_border,
                };
                chip.h(px(ui::ICON_BUTTON_SIZE))
                    .border_1()
                    .border_color(border)
                    .bg(ui.input_background)
            })
            .map(|chip| match on {
                true => chip.bg(ui.accent_soft).font_weight(FontWeight::MEDIUM),
                false => chip.hover(move |style| style.bg(ui.hover).text_color(ui.foreground)),
            })
            .children(spec.badge.as_deref().map(|badge| {
                div()
                    .text_size(px(10.5))
                    .text_color(ui.accent_text)
                    .child(single_line(badge))
            }))
            .into_any_element()
    }

    /// A section of the window: the open one stands out.
    fn render_section(
        &self,
        id: &str,
        spec: &ButtonSpec,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = spec.primary;
        let (color, icon) = match on {
            true => (ui.foreground, ui.accent_text),
            false => (ui.text_soft, ui.text_muted),
        };
        let badge = spec.badge.as_deref().map(|badge| {
            div()
                .flex_none()
                .text_size(px(11.))
                .text_color(ui.text_muted)
                .child(single_line(badge))
        });
        self.choice_part(id, spec, 15., icon, ui, cx)
            .w_full()
            .h(px(30.))
            .px(px(9.))
            .gap(px(9.))
            .rounded(px(ui::RADIUS_MD - 2.))
            .text_size(px(13.))
            .text_color(color)
            .map(|section| match on {
                true => section.bg(ui.pressed).font_weight(FontWeight::MEDIUM),
                false => section.hover(move |style| style.bg(ui.hover).text_color(ui.foreground)),
            })
            .when(badge.is_some(), |section| section.child(div().flex_1()))
            .children(badge)
            .into_any_element()
    }

    /// Records where the button is drawn: a picker of the plugin opens under it.
    fn place_here(&self, id: &str) -> impl IntoElement + use<> {
        let (bounds, id) = (self.element_bounds.clone(), id.to_string());
        canvas(
            move |place, _, _| {
                bounds.borrow_mut().insert(id, place);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// A button of a choice without its shape: the icon, the label, the press.
    fn choice_part(
        &self,
        id: &str,
        spec: &ButtonSpec,
        icon_size: f32,
        color: gpui::Hsla,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let glyph = spec
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui))
            .map(|glyph| glyph.render(color).size(px(icon_size)).flex_none());
        let element = id.to_string();
        div()
            .id(ElementId::Name(format!("plugin-choice-{id}").into()))
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .whitespace_nowrap()
            .text_size(px(12.5))
            .text_color(color)
            .child(self.place_here(id))
            .children(glyph)
            .children(
                spec.label
                    .as_deref()
                    .map(|label| div().min_w_0().truncate().child(single_line(label))),
            )
            .when_some(spec.tooltip.as_deref(), |part, tooltip| {
                part.tooltip(ui::tooltip(single_line(tooltip), None))
            })
            .when(!spec.enabled, |part| part.opacity(ui::UNAVAILABLE_OPACITY))
            .when(spec.enabled, |part| {
                part.cursor_pointer().on_click(
                    cx.listener(move |this, _, _, cx| this.emit(&element, UiEvent::Clicked, cx)),
                )
            })
    }
}
