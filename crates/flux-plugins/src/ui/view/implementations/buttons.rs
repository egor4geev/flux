use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{BadgeSpec, ButtonSpec, ToggleSpec, ToggleStyle, Tone};

use gpui::prelude::*;
use gpui::{AnyElement, Context, ElementId, FontWeight, SharedString, div, px};

use crate::base::components::{self as ui, CheckState};
use crate::base::icons::{IconName, icon, plugin_icon};
use crate::base::motion;
use crate::base::theme::{self, Theme, UiColors};
use crate::model::view::single_line;
use crate::ui::view::{
    Parent, PluginView, TEXT_SIZE, count_pill, text_button_with_icon, tone_color,
};

impl PluginView {
    pub(in crate::ui::view) fn flip(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        self.toggled.insert(id.to_string(), on);
        self.emit(id, UiEvent::Toggled(on), cx);
        cx.notify();
    }

    /// A badge (API 0.3): a colored label; with `menu` it is a dropdown — a button of a toolbar's
    /// height with the label and a chevron (a status with its transitions, the board to show),
    /// and a click is `clicked`.
    pub(in crate::ui::view) fn render_badge(
        &self,
        id: &str,
        spec: &BadgeSpec,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let neutral = matches!(spec.tone, Tone::Normal | Tone::Muted);
        let color = match spec.tone {
            // A neutral badge is muted, as the tree's badges.
            Tone::Normal | Tone::Muted => ui.text_muted,
            tone => tone_color(tone, ui),
        };
        if !spec.menu {
            return ui::badge(single_line(&spec.text), color).into_any_element();
        }
        // A neutral dropdown reads as a field's button; a toned one keeps its color as a chip.
        let (text_color, background, border, hover) = if neutral {
            (
                ui.foreground,
                ui.input_background,
                ui.input_border,
                ui.hover,
            )
        } else {
            (
                color,
                UiColors::tint(color, 0.14),
                UiColors::tint(color, 0.32),
                UiColors::tint(color, 0.22),
            )
        };
        let element = id.to_string();
        div()
            .id(ElementId::Name(format!("plugin-badge-{id}").into()))
            .flex_none()
            .max_w(px(320.))
            .h(px(ui::ICON_BUTTON_SIZE))
            .pl(px(10.))
            .pr(px(7.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(border)
            .bg(background)
            .text_size(px(theme::TEXT_SM))
            .font_weight(FontWeight::MEDIUM)
            .text_color(text_color)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .active(motion::press)
            .child(div().min_w_0().truncate().child(single_line(&spec.text)))
            .child(
                icon(
                    IconName::ChevronDown,
                    if neutral { ui.text_muted } else { color },
                )
                .size(px(12.)),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.emit(&element, UiEvent::Clicked, cx)))
            .into_any_element()
    }

    pub(in crate::ui::view) fn render_button(
        &self,
        id: &str,
        spec: &ButtonSpec,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let element_id = ElementId::Name(format!("plugin-button-{id}").into());
        // At work after its press (API 0.5): the spinner in place of the icon, the label stays,
        // no press.
        if spec.busy {
            let label = spec.label.as_deref().map(|label| single_line(label).into());
            let button = ui::busy_button(element_id, label, spec.primary, ui);
            return match spec.tooltip.as_deref() {
                Some(tooltip) => button.tooltip(ui::tooltip(single_line(tooltip), None)),
                None => button,
            }
            .into_any_element();
        }
        let button_icon = spec
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        let label = spec.label.as_deref().map(single_line);
        let has_label = label.is_some();
        let button = match (label, button_icon) {
            // The accent button keeps its icon, before the label, as the other buttons do.
            (Some(label), Some(button_icon)) if spec.primary => match spec.badge.as_deref() {
                None => ui::primary_button(element_id, label, spec.enabled, ui)
                    .pl(px(8.))
                    .gap_1p5()
                    .flex_row_reverse()
                    .justify_end()
                    .child(button_icon.render(ui.accent_label()).size(px(14.))),
                // With a count after the label: in order, the frame's own label left empty.
                Some(badge) => {
                    ui::primary_button(element_id, SharedString::default(), spec.enabled, ui)
                        .pl(px(8.))
                        .child(button_icon.render(ui.accent_label()).size(px(14.)).mr_1p5())
                        .child(label)
                        .child(count_pill(badge, true, ui).ml(px(6.)))
                }
            },
            (Some(label), None) if spec.primary => {
                ui::primary_button(element_id, label, spec.enabled, ui)
            }
            (Some(label), Some(button_icon)) => text_button_with_icon(
                element_id,
                button_icon.render(ui.text_muted).size(px(14.)),
                label,
                ui,
            ),
            (Some(label), None) => ui::text_button(element_id, label, false, ui),
            (None, Some(button_icon)) => ui::icon_button_plugin(element_id, &button_icon, ui),
            (None, None) => ui::icon_button(element_id, IconName::More, ui),
        };
        // A count (API 0.5): a pill after the label; on an icon button, at its corner.
        let button = match spec.badge.as_deref() {
            Some(badge) if has_label && spec.primary => match spec.icon.is_some() {
                true => button,
                false => button.gap_1p5().child(count_pill(badge, true, ui)),
            },
            Some(badge) if has_label => button.gap_1p5().child(count_pill(badge, false, ui)),
            Some(badge) => button.relative().child(
                count_pill(badge, false, ui)
                    .absolute()
                    .top(px(-4.))
                    .right(px(-5.))
                    .min_w(px(14.))
                    .h(px(14.))
                    .px(px(3.))
                    .text_size(px(9.)),
            ),
            None => button,
        };
        let button = match spec.tooltip.as_deref() {
            Some(tooltip) => button.tooltip(ui::tooltip(single_line(tooltip), None)),
            None => button,
        };
        // Unavailable: dimmed, no hover or press; the change fades.
        let button = ui::available(button, spec.enabled);
        if !spec.enabled {
            return button.into_any_element();
        }
        let element = id.to_string();
        button
            .on_click(cx.listener(move |this, _, _, cx| this.emit(&element, UiEvent::Clicked, cx)))
            .into_any_element()
    }

    pub(in crate::ui::view) fn render_toggle(
        &self,
        id: &str,
        spec: &ToggleSpec,
        parent: Parent,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let on = self.toggled.get(id).copied().unwrap_or(spec.on);
        let element = id.to_string();
        let label = div()
            .min_w_0()
            .truncate()
            .text_size(px(TEXT_SIZE))
            .text_color(ui.foreground)
            .child(single_line(&spec.label));
        let row = div()
            .id(ElementId::Name(format!("plugin-toggle-{id}").into()))
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.flip(&element, !on, cx)));
        let id = ElementId::Name(format!("plugin-toggle-control-{id}").into());
        match spec.style {
            // A switch is a setting: the label on the left, the switch at the end of the line.
            ToggleStyle::Switch => row
                .when(parent != Parent::Row, |row| row.w_full())
                .child(label.flex_1())
                .child(ui::switch(id, on, ui)),
            ToggleStyle::Checkbox => row
                .child(ui::checkbox(id, CheckState::from_bool(on), ui))
                .child(label),
        }
        .into_any_element()
    }
}
