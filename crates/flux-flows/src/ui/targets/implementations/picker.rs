use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, MouseButton, div, px};

use crate::model::targets::{TargetPickerMode, TargetRow, filter_ids};
use crate::ui::editor::FlowsView;
use crate::ui::inspector::head_text;
use crate::ui::targets::TargetPicker;
use crate::view::catalog;
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

impl FlowsView {
    /// The open list of chats over the window: the search, the chats, ✓ on the bound ones.
    pub(in crate::ui) fn render_target_picker(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let picker = self.target_picker.as_ref()?;
        let window = self.root_bounds.get().size;
        Some(
            div()
                .id("flows-target-picker-backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .bg(UiColors::tint(ui.shadow, 0.30))
                .flex()
                .items_start()
                .justify_center()
                .pt(px(56.))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.close_target_picker(window, cx);
                    }),
                )
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .child(
                    ui::popover(ui)
                        .w(px((f32::from(window.width) - 32.).clamp(280., 440.)))
                        .max_h(px((f32::from(window.height) - 84.).clamp(220., 440.)))
                        .flex()
                        .flex_col()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(self.target_search(ui))
                        .child(self.target_list(picker, ui, cx)),
                )
                .into_any_element(),
        )
    }

    fn target_search(&self, ui: UiColors) -> Div {
        div()
            .flex_none()
            .p(px(10.))
            .border_b_1()
            .border_color(ui.divider)
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon(IconName::Search, ui.text_muted).size(px(15.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.target_search_input.clone()),
            )
            .child(ui::tag("Esc", ui))
    }

    fn target_list(
        &self,
        picker: &TargetPicker,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rows = self.target_picker_rows(cx);
        let bound: Vec<String> = match &picker.mode {
            TargetPickerMode::Trigger => filter_ids(&self.form_trigger_settings(cx), &picker.field),
            TargetPickerMode::Action { .. } => self
                .form_action_arg(&picker.field, cx)
                .map(|value| vec![value.trim().to_string()])
                .unwrap_or_default(),
        };
        let selected = picker.selected.min(rows.len().saturating_sub(1));
        let nothing = rows.is_empty().then(|| {
            if self.offered_targets(&picker.plugin, cx).is_empty() {
                let plugin = catalog::plugin_display_name(&picker.plugin, cx);
                trf("No chats — add a chat in {0}", &[&plugin])
            } else {
                tr("No matching chats.").to_string()
            }
        });
        if picker.needs_scroll.take() && !rows.is_empty() {
            picker.scroll.scroll_to_item(selected);
        }
        let rows: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| self.target_row(index, row, index == selected, &bound, ui, cx))
            .collect();
        div()
            .id("flows-target-picker-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&picker.scroll)
            .p(px(6.))
            .flex()
            .flex_col()
            .children(nothing.map(|text| {
                div()
                    .py(px(16.))
                    .text_center()
                    .text_size(px(theme::TEXT_SM + 0.5))
                    .text_color(ui.text_muted)
                    .child(text)
            }))
            .children(rows)
    }

    fn target_row(
        &self,
        index: usize,
        row: TargetRow,
        selected: bool,
        bound: &[String],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, about, private, checked, glyph) = match &row {
            TargetRow::FromTrigger(template) => (
                tr("From trigger").to_string(),
                template.clone(),
                false,
                bound.contains(template),
                IconName::Bolt,
            ),
            TargetRow::Target(target) => (
                target.title.clone(),
                target.detail.clone().unwrap_or_default(),
                target.private,
                bound.contains(&target.id),
                if target.private {
                    IconName::Hidden
                } else {
                    IconName::Chat
                },
            ),
        };
        let text = if about.is_empty() {
            div().flex_1().min_w_0().truncate().child(title)
        } else {
            head_text(title, about, ui)
        };
        div()
            .id(("target-picker-row", index))
            .min_h(px(38.))
            .px(px(9.))
            .py(px(5.))
            .rounded(px(ui::RADIUS_SM))
            .flex()
            .items_center()
            .gap(px(9.))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(picker) = &mut this.target_picker {
                    picker.selected = index;
                }
                this.click_target_row(row.clone(), window, cx);
            }))
            .child(
                icon(glyph, if private { ui.violet } else { ui.text_muted })
                    .size(px(15.))
                    .flex_none(),
            )
            .child(text)
            .when(private, |row| {
                row.child(ui::badge(tr("Hidden chat"), ui.violet))
            })
            .child(div().flex_none().size(px(14.)).when(checked, |mark| {
                mark.child(icon(IconName::Check, ui.accent_text).size(px(14.)))
            }))
            .into_any_element()
    }
}
