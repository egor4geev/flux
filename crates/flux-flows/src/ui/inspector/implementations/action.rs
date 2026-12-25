use flux_flow::Flow;
use gpui::prelude::*;
use gpui::{ClipboardItem, Context, Div, FontWeight, div, px};
use serde_json::Value;

use crate::ui::editor::{FlowsView, plugin_short_name};
use crate::ui::inspector::{
    append_text, flow_template_vars, insp_field, insp_group, insp_param, insp_section, insp_title,
    insp_vars, readonly_kv,
};
use crate::view::catalog;
use flux_base::components::{self as ui, NoticeKind};
use flux_base::i18n::tr;
use flux_base::theme::UiColors;

impl FlowsView {
    /// A plugin's tool: which it is and what it is called with, field by field or as JSON.
    pub(super) fn render_plugin_action_inspector(
        &self,
        flow: &Flow,
        cfg: &flux_flow::PluginActionConfig,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let has_fields = !self.action_params.is_empty();
        let as_json = self.action_raw_json_mode || !has_fields;
        let toggle = ui::quiet_button(
            "action-toggle-json",
            if as_json { tr("Fields") } else { "JSON" },
            ui,
        )
        .on_click(cx.listener(|this, _, _, cx| this.toggle_action_raw_json_mode(cx)));
        let fields = insp_group(ui)
            .child(
                div()
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .font_weight(FontWeight::NORMAL)
                    .child(insp_title(tr("Fields")))
                    .when(has_fields, |head| head.child(toggle)),
            )
            .map(|section| {
                if as_json {
                    self.action_json(section, ui, cx)
                } else {
                    self.action_fields(section, cfg, ui, cx)
                }
            })
            .child(insp_vars(
                "act-var-chip",
                flow_template_vars(flow).iter().map(|var| var.to_string()),
                tr("Insert into active parameter or copy"),
                ui,
                cx,
                |this, var, cx| this.use_action_var(var, cx),
            ));
        div()
            .child(
                insp_section(tr("Tool"), ui)
                    .child(readonly_kv(
                        tr("Plugin"),
                        &plugin_short_name(&cfg.plugin_id, cx),
                        ui,
                    ))
                    .child(readonly_kv(tr("Tool"), &cfg.tool_name, ui)),
            )
            .child(fields)
    }

    fn action_json(&self, section: Div, ui: UiColors, cx: &Context<Self>) -> Div {
        let text = self.action_raw_json_input.read(cx).text();
        let invalid =
            !text.trim().is_empty() && serde_json::from_str::<Value>(text.trim()).is_err();
        section
            .child(insp_field(
                tr("Arguments JSON"),
                self.action_raw_json_input.clone(),
                ui,
            ))
            .when(invalid, |section| {
                section.child(ui::notice(
                    NoticeKind::Error,
                    tr("Invalid JSON — keeping previous arguments until fixed"),
                    ui,
                ))
            })
    }

    fn action_fields(
        &self,
        section: Div,
        cfg: &flux_flow::PluginActionConfig,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        // The target argument has its own picker above.
        let target =
            catalog::tool_target_arg(&cfg.plugin_id, &cfg.tool_name, cx).map(|target| target.field);
        let view = cx.entity().downgrade();
        section.children(
            self.action_params
                .iter()
                .enumerate()
                .filter(|(_, param)| target.as_deref() != Some(param.name.as_str()))
                .map(|(index, param)| {
                    insp_param(
                        ("act-param", index),
                        param,
                        ui,
                        view.clone(),
                        |this, index| {
                            this.action_last_focused_param = Some(index);
                        },
                    )
                }),
        )
    }

    /// Copies a variable and, with the fields shown, adds it to the one last typed into.
    fn use_action_var(&mut self, var: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(var.to_string()));
        if self.action_raw_json_mode {
            return;
        }
        let index = self.action_last_focused_param.unwrap_or(0);
        if let Some(field) = self.action_params.get(index) {
            append_text(&field.input.clone(), var, false, cx);
        }
    }
}
