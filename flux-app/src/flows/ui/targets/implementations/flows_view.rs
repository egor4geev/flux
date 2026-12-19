use std::cell::Cell;
use std::collections::HashMap;

use flux_flow::{Flow, NodeKind};
use flux_plugin::automation::AutomationTarget;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Focusable as _, FontWeight, IntoElement, MouseButton, ScrollHandle,
    Window, div, px,
};
use serde_json::{Map, Value};

use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM, RADIUS_XL, RADIUS_XS};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::flows::ui::editor::{
    FlowsView, OverlayMetrics, collect_params_json, format_param_value,
};
use crate::flows::ui::targets::{
    BoundLabel, TargetPicker, TargetPickerMode, TargetRow, bound_label, channel_for, choose_button,
    filter_ids, from_trigger_template, hidden_hint, label_text, picker_rows, target_chip,
    target_section, with_filter_ids,
};
use crate::flows::view::catalog::{self, TriggerTarget, tool_target_arg, trigger_target};
use crate::i18n::{tr, trf};

impl FlowsView {
    /// The plugin's targets offered to the pickers now.
    fn offered_targets(&self, plugin: &str, cx: &App) -> Vec<AutomationTarget> {
        self.model(cx)
            .map(|m| m.read(cx).plugin_targets(plugin))
            .unwrap_or_default()
    }

    /// The targets of every plugin the flow uses, cached per `targets_gen` (the canvas chips).
    pub(in crate::flows::ui) fn targets_by_plugin(
        &self,
        flow: &Flow,
        cx: &App,
    ) -> HashMap<String, Vec<AutomationTarget>> {
        let Some(model) = self.model(cx) else {
            return HashMap::new();
        };
        let model = model.read(cx);
        let generation = model.targets_gen();
        let mut cache = self.targets_cache.borrow_mut();
        if cache.as_ref().is_none_or(|(g, _)| *g != generation) {
            *cache = Some((generation, HashMap::new()));
        }
        let Some((_, map)) = cache.as_mut() else {
            return HashMap::new();
        };
        for node in &flow.nodes {
            let plugin = match &node.kind {
                NodeKind::Trigger(cfg) => &cfg.plugin_id,
                NodeKind::PluginAction(cfg) => &cfg.plugin_id,
                _ => continue,
            };
            if !map.contains_key(plugin) {
                map.insert(plugin.clone(), model.plugin_targets(plugin));
            }
        }
        map.clone()
    }

    /// The flow's private ids with the ones picked in the open form.
    fn form_private_ids(&self, flow: &Flow) -> Vec<String> {
        let mut ids = flow.private_targets.clone();
        for id in &self.form_private_picks {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        ids
    }

    /// The selected trigger's settings as the form has them: its parameter fields or its JSON (the
    /// saved settings while the JSON is invalid).
    fn form_trigger_settings(&self, cx: &App) -> Value {
        if !self.trigger_params.is_empty() {
            return collect_params_json(&self.trigger_params, cx);
        }
        let text = self.trigger_settings_json_input.read(cx).text();
        let text = text.trim();
        if text.is_empty() {
            return Value::Object(Map::new());
        }
        serde_json::from_str(text).unwrap_or_else(|_| {
            self.current_flow(cx)
                .and_then(|flow| {
                    let id = self.selected_node.as_ref()?;
                    match &flow.node(id)?.kind {
                        NodeKind::Trigger(cfg) => Some(cfg.settings.clone()),
                        _ => None,
                    }
                })
                .unwrap_or(Value::Null)
        })
    }

    /// Writes the selected trigger's settings back into the form (fields or JSON), so the picker
    /// and the JSON never disagree.
    fn set_form_trigger_settings(&mut self, settings: Value, cx: &mut Context<Self>) {
        self.loading_form = true;
        if self.trigger_params.is_empty() {
            let text = serde_json::to_string(&settings).unwrap_or_else(|_| "{}".into());
            self.trigger_settings_json_input
                .update(cx, |i, cx| i.set_text(&text, cx));
        } else {
            let props = catalog::load_trigger_schema_properties(
                &self.form_trigger_plugin,
                &self.form_trigger_id,
                cx,
            );
            self.trigger_params = self.build_schema_param_editors(props, &settings, cx);
        }
        self.loading_form = false;
        self.on_form_edited(cx);
    }

    /// Binds or unbinds `target` on the selected trigger.
    fn toggle_trigger_target(
        &mut self,
        field: &str,
        target: &AutomationTarget,
        cx: &mut Context<Self>,
    ) {
        let settings = self.form_trigger_settings(cx);
        let mut ids = filter_ids(&settings, field);
        if let Some(pos) = ids.iter().position(|id| id == &target.id) {
            ids.remove(pos);
        } else {
            ids.push(target.id.clone());
            if target.private && !self.form_private_picks.contains(&target.id) {
                self.form_private_picks.push(target.id.clone());
            }
        }
        self.set_form_trigger_settings(with_filter_ids(&settings, field, &ids), cx);
    }

    fn unbind_trigger_target(&mut self, field: &str, id: &str, cx: &mut Context<Self>) {
        let settings = self.form_trigger_settings(cx);
        let ids: Vec<String> = filter_ids(&settings, field)
            .into_iter()
            .filter(|v| v != id)
            .collect();
        self.set_form_trigger_settings(with_filter_ids(&settings, field, &ids), cx);
    }

    /// The selected action block's target argument as the form has it.
    fn form_action_arg(&self, field: &str, cx: &App) -> Option<String> {
        if !self.action_raw_json_mode
            && let Some(param) = self.action_params.iter().find(|p| p.name == field)
        {
            return Some(param.input.read(cx).text());
        }
        let text = self.action_raw_json_input.read(cx).text();
        let value: Value = serde_json::from_str(text.trim()).ok()?;
        value.get(field).map(format_param_value)
    }

    /// Sets the selected action block's target argument, and the approval card's target and
    /// channel with it.
    fn set_form_action_target(
        &mut self,
        field: &str,
        value: &str,
        target_template: String,
        channel_template: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.loading_form = true;
        let param = (!self.action_raw_json_mode)
            .then(|| self.action_params.iter().find(|p| p.name == field))
            .flatten()
            .map(|p| p.input.clone());
        if let Some(input) = param {
            input.update(cx, |i, cx| i.set_text(value, cx));
        }
        // The JSON too, so switching between the fields and the JSON keeps the pick.
        let text = self.action_raw_json_input.read(cx).text();
        let mut args = serde_json::from_str::<Value>(text.trim())
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(|| Value::Object(Map::new()));
        if let Some(map) = args.as_object_mut() {
            map.insert(field.to_string(), Value::String(value.to_string()));
        }
        let text = serde_json::to_string(&args).unwrap_or_else(|_| "{}".into());
        self.action_raw_json_input
            .update(cx, |i, cx| i.set_text(&text, cx));
        self.form_action_templates = Some((Some(target_template), channel_template));
        self.loading_form = false;
        self.on_form_edited(cx);
    }

    fn pick_action_row(&mut self, field: &str, row: &TargetRow, cx: &mut Context<Self>) {
        let Some(plugin) = self.target_picker.as_ref().map(|p| p.plugin.clone()) else {
            return;
        };
        match row {
            TargetRow::FromTrigger(template) => {
                let channel = catalog::default_action_templates(&plugin, Some(field)).1;
                self.set_form_action_target(field, template, template.clone(), channel, cx);
            }
            TargetRow::Target(target) => {
                if target.private && !self.form_private_picks.contains(&target.id) {
                    self.form_private_picks.push(target.id.clone());
                }
                let channel = channel_for(&catalog::plugin_display_name(&plugin, cx), target);
                self.set_form_action_target(
                    field,
                    &target.id,
                    target.id.clone(),
                    Some(channel),
                    cx,
                );
            }
        }
    }

    pub(in crate::flows::ui) fn open_target_picker(
        &mut self,
        plugin: String,
        field: String,
        mode: TargetPickerMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.target_picker = Some(TargetPicker {
            plugin,
            field,
            mode,
            selected: 0,
            needs_scroll: Cell::new(true),
            scroll: ScrollHandle::new(),
        });
        self.target_search_input
            .update(cx, |i, cx| i.set_text("", cx));
        let handle = self.target_search_input.focus_handle(cx);
        window.focus(&handle);
        cx.notify();
    }

    pub(in crate::flows::ui) fn close_target_picker(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.target_picker.take().is_some() {
            window.focus(&self.focus_handle);
            cx.notify();
        }
    }

    pub(in crate::flows::ui) fn target_picker_rows(&self, cx: &App) -> Vec<TargetRow> {
        let Some(picker) = &self.target_picker else {
            return Vec::new();
        };
        let query = self.target_search_input.read(cx).text();
        picker_rows(
            &picker.mode,
            &self.offered_targets(&picker.plugin, cx),
            &query,
        )
    }

    /// ↑ / ↓ in the open picker.
    pub(in crate::flows::ui) fn target_picker_step(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.target_picker_rows(cx).len();
        if let Some(picker) = &mut self.target_picker {
            picker.selected = if down {
                (picker.selected + 1).min(count.saturating_sub(1))
            } else {
                picker.selected.saturating_sub(1)
            };
            picker.needs_scroll.set(true);
            cx.notify();
        }
    }

    /// ↵ in the open picker: toggles the selected row (a trigger) or picks it (an action block).
    pub(in crate::flows::ui) fn target_picker_confirm(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.target_picker_rows(cx);
        let Some(picker) = &self.target_picker else {
            return;
        };
        let Some(row) = rows.get(picker.selected.min(rows.len().saturating_sub(1))) else {
            return;
        };
        self.click_target_row(row.clone(), window, cx);
    }

    fn click_target_row(&mut self, row: TargetRow, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = &self.target_picker else {
            return;
        };
        let field = picker.field.clone();
        match (&picker.mode, &row) {
            (TargetPickerMode::Trigger, TargetRow::Target(target)) => {
                self.toggle_trigger_target(&field, target, cx);
            }
            (TargetPickerMode::Action { .. }, _) => {
                self.pick_action_row(&field, &row, cx);
                self.close_target_picker(window, cx);
            }
            _ => {}
        }
    }

    /// The «Chat» section of a plugin trigger with a target field: the bound targets as chips,
    /// «All available to agents» when none, «Choose a chat…», and the hidden chat's hint.
    pub(in crate::flows::ui) fn render_trigger_target_section(
        &self,
        flow: &Flow,
        plugin: &str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let TriggerTarget { field, title } = trigger_target(plugin, &self.form_trigger_id, cx)?;
        let ids = filter_ids(&self.form_trigger_settings(cx), &field);
        let targets = self.offered_targets(plugin, cx);
        let private_ids = self.form_private_ids(flow);
        let labels: Vec<(String, BoundLabel)> = ids
            .iter()
            .map(|id| (id.clone(), bound_label(id, &targets, &private_ids)))
            .collect();
        let any_private = labels.iter().any(|(_, l)| l.is_private());

        let chips = labels.into_iter().enumerate().map(|(i, (id, label))| {
            let field = field.clone();
            target_chip(
                ("trigger-target-chip", i),
                label.is_private(),
                label == BoundLabel::Unavailable,
                ui,
            )
            .child(label_text(&label, ui))
            .child(
                div()
                    .id(("trigger-target-remove", i))
                    .flex_none()
                    .rounded(px(RADIUS_XS))
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover))
                    .child(icon(IconName::Close, ui.text_muted).size(px(10.)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.unbind_trigger_target(&field, &id, cx);
                    })),
            )
            .into_any_element()
        });
        let plugin_id = plugin.to_string();
        Some(
            target_section(title, ui)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1p5()
                        .when(ids.is_empty(), |row| {
                            row.child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.text_muted)
                                    .child(tr("All available to agents")),
                            )
                        })
                        .children(chips),
                )
                .child(
                    choose_button("trigger-target-choose", ui).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.open_target_picker(
                                plugin_id.clone(),
                                field.clone(),
                                TargetPickerMode::Trigger,
                                window,
                                cx,
                            );
                        },
                    )),
                )
                .when(any_private, |sec| sec.child(hidden_hint(plugin, ui, cx)))
                .into_any_element(),
        )
    }

    /// The target argument of an action block whose tool has one: «From trigger» or the picked
    /// target, and «Choose a chat…».
    pub(in crate::flows::ui) fn render_action_target_section(
        &self,
        flow: &Flow,
        cfg: &flux_flow::PluginActionConfig,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let TriggerTarget { field, title } = tool_target_arg(&cfg.plugin_id, &cfg.tool_name, cx)?;
        let value = self.form_action_arg(&field, cx).unwrap_or_default();
        let value = value.trim().to_string();
        let from_trigger = from_trigger_template(flow, &cfg.plugin_id, cx);
        let targets = self.offered_targets(&cfg.plugin_id, cx);
        let private_ids = self.form_private_ids(flow);
        let current: Option<AnyElement> = if value.is_empty() {
            None
        } else if from_trigger.as_deref() == Some(value.as_str()) {
            Some(
                target_chip("action-target-chip", false, false, ui)
                    .child(icon(IconName::Bolt, ui.accent_text).size(px(11.)))
                    .child(tr("From trigger"))
                    .into_any_element(),
            )
        } else if value.contains("{{") {
            Some(
                div()
                    .px_2()
                    .py_1()
                    .rounded(px(RADIUS_SM))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.input_border)
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(value.clone())
                    .into_any_element(),
            )
        } else {
            let label = bound_label(&value, &targets, &private_ids);
            Some(
                target_chip(
                    "action-target-chip",
                    label.is_private(),
                    label == BoundLabel::Unavailable,
                    ui,
                )
                .child(label_text(&label, ui))
                .into_any_element(),
            )
        };
        let private = !value.contains("{{")
            && !value.is_empty()
            && bound_label(&value, &targets, &private_ids).is_private();
        let plugin_id = cfg.plugin_id.clone();
        Some(
            target_section(title, ui)
                .children(current)
                .child(
                    choose_button("action-target-choose", ui).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.open_target_picker(
                                plugin_id.clone(),
                                field.clone(),
                                TargetPickerMode::Action {
                                    from_trigger: from_trigger.clone(),
                                },
                                window,
                                cx,
                            );
                        },
                    )),
                )
                .when(private, |sec| {
                    sec.child(hidden_hint(&cfg.plugin_id, ui, cx))
                })
                .into_any_element(),
        )
    }

    /// The open target picker over the canvas: search, the targets (title, detail, the hidden
    /// mark), ✓ on the bound ones.
    pub(in crate::flows::ui) fn render_target_picker(
        &self,
        metrics: OverlayMetrics,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let picker = self.target_picker.as_ref()?;
        let targets = self.offered_targets(&picker.plugin, cx);
        let rows = self.target_picker_rows(cx);
        let bound: Vec<String> = match &picker.mode {
            TargetPickerMode::Trigger => filter_ids(&self.form_trigger_settings(cx), &picker.field),
            TargetPickerMode::Action { .. } => self
                .form_action_arg(&picker.field, cx)
                .map(|v| vec![v.trim().to_string()])
                .unwrap_or_default(),
        };
        let selected = picker.selected.min(rows.len().saturating_sub(1));
        let panel_w = (metrics.viewport_w - 32.0).clamp(280.0, 460.0);
        let max_h = (metrics.viewport_h - 84.0).clamp(220.0, 440.0);
        let plugin_name = catalog::plugin_display_name(&picker.plugin, cx);

        let children: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(i, row)| {
                let is_sel = i == selected;
                let (title, detail, private, checked, glyph) = match &row {
                    TargetRow::FromTrigger(template) => (
                        tr("From trigger").to_string(),
                        Some(template.clone()),
                        false,
                        bound.contains(template),
                        IconName::Bolt,
                    ),
                    TargetRow::Target(t) => (
                        t.title.clone(),
                        t.detail.clone(),
                        t.private,
                        bound.contains(&t.id),
                        if t.private {
                            IconName::Hidden
                        } else {
                            IconName::Chat
                        },
                    ),
                };
                div()
                    .id(("target-picker-row", i))
                    .px_2p5()
                    .py_1p5()
                    .rounded(px(RADIUS_MD))
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .cursor_pointer()
                    .when(is_sel, |r| r.bg(ui.list_selected))
                    .when(!is_sel, |r| r.hover(move |s| s.bg(ui.hover)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        if let Some(p) = &mut this.target_picker {
                            p.selected = i;
                        }
                        this.click_target_row(row.clone(), window, cx);
                    }))
                    .child(
                        icon(glyph, if private { ui.violet } else { ui.text_muted })
                            .size(px(14.))
                            .flex_none(),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .child(title),
                            )
                            .children(detail.map(|d| {
                                div()
                                    .truncate()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .child(d)
                            })),
                    )
                    .when(private, |r| {
                        r.child(ui::badge(tr("Hidden chat"), ui.violet))
                    })
                    .child(div().flex_none().size(px(14.)).when(checked, |d| {
                        d.child(icon(IconName::Check, ui.accent_text).size(px(14.)))
                    }))
                    .into_any_element()
            })
            .collect();
        if picker.needs_scroll.take() && !children.is_empty() {
            picker.scroll.scroll_to_item(selected);
        }
        let empty_text = if targets.is_empty() {
            trf("No chats — add a chat in {0}", &[&plugin_name])
        } else {
            tr("No matching chats.").to_string()
        };

        Some(
            div()
                .id("flows-target-picker-backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .bg(UiColors::tint(ui.shadow, 0.42))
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
                    div()
                        .id("flows-target-picker-panel")
                        .w(px(panel_w))
                        .max_h(px(max_h))
                        .rounded(px(RADIUS_XL))
                        .bg(ui.elevated)
                        .border_1()
                        .border_color(ui.elevated_border)
                        .shadow(ui::popover_shadow(ui))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(ui::sheen(ui, RADIUS_XL))
                        .child(
                            div()
                                .flex_none()
                                .px_3()
                                .py_2p5()
                                .border_b_1()
                                .border_color(ui.divider)
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(icon(IconName::Search, ui.text_muted).size(px(14.)))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(self.target_search_input.clone()),
                                )
                                .child(
                                    div()
                                        .px_1p5()
                                        .py(px(2.))
                                        .rounded(px(RADIUS_XS))
                                        .bg(ui.input_background)
                                        .border_1()
                                        .border_color(ui.divider)
                                        .text_size(px(10.5))
                                        .text_color(ui.text_muted)
                                        .child("Esc"),
                                ),
                        )
                        .child(
                            div()
                                .id("flows-target-picker-list")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .track_scroll(&picker.scroll)
                                .p_2()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .when(children.is_empty(), |col| {
                                    col.child(
                                        div()
                                            .py_4()
                                            .text_center()
                                            .text_size(px(theme::TEXT_SM))
                                            .text_color(ui.text_muted)
                                            .child(empty_text),
                                    )
                                })
                                .children(children),
                        ),
                )
                .into_any_element(),
        )
    }
}
