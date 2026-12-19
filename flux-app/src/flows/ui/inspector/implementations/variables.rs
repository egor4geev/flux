use flux_flow::{Flow, NodeKind};
use gpui::prelude::*;
use gpui::{ClipboardItem, Context, IntoElement, div, px};
use serde_json::Value;

use crate::base::components::{self as ui, RADIUS_XS};
use crate::base::theme::{self, UiColors};
use crate::flows::ui::editor::FlowsView;
use crate::i18n::tr;

/// Extracts top-level template placeholders (`{{prefix.key}}`) from a JSON object for clickable
/// insertion chips in the Inspector's "Data" tab.
pub(in crate::flows::ui::inspector) fn extract_template_vars(
    prefix: &str,
    value: &Value,
) -> Vec<String> {
    let Some(obj) = value.as_object() else {
        return Vec::new();
    };
    obj.keys()
        .take(10)
        .map(|k| format!("{{{{{prefix}.{k}}}}}"))
        .collect()
}

/// Caps displayed step JSON so huge tool outputs never stall Inspector renders.
pub(in crate::flows::ui::inspector) fn truncate_json_display(pretty: &str) -> String {
    const MAX_BYTES: usize = 16_384;
    if pretty.len() <= MAX_BYTES {
        return pretty.to_string();
    }
    let mut end = MAX_BYTES;
    while end > 0 && !pretty.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n…", &pretty[..end])
}

pub(in crate::flows::ui::inspector) fn flow_template_vars(flow: &Flow) -> &'static [&'static str] {
    let is_tracker = flow
        .nodes
        .iter()
        .any(|n| matches!(&n.kind, NodeKind::Trigger(cfg) if cfg.plugin_id == "flux.yandex"));
    if is_tracker {
        &[
            "{{trigger.key}}",
            "{{trigger.summary}}",
            "{{trigger.author}}",
            "{{trigger.comment_text}}",
            "{{last.text}}",
            "{{approved.text}}",
        ]
    } else {
        &[
            "{{trigger.chat}}",
            "{{trigger.chat_title}}",
            "{{trigger.sender}}",
            "{{trigger.text}}",
            "{{last.text}}",
            "{{approved.text}}",
        ]
    }
}

pub(in crate::flows::ui::inspector) fn flow_field_hints(flow: &Flow) -> &'static [&'static str] {
    let is_tracker = flow
        .nodes
        .iter()
        .any(|n| matches!(&n.kind, NodeKind::Trigger(cfg) if cfg.plugin_id == "flux.yandex"));
    if is_tracker {
        &[
            "trigger.queue",
            "trigger.status",
            "trigger.author",
            "trigger.comment_text",
        ]
    } else {
        &[
            "trigger.text",
            "trigger.chat_title",
            "trigger.sender",
            "trigger.chat_kind",
        ]
    }
}

pub(in crate::flows::ui::inspector) fn render_copyable_var_chips(
    prefix: &'static str,
    vars: &'static [&'static str],
    ui: UiColors,
    cx: &mut Context<FlowsView>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_wrap()
        .gap_1()
        .children(vars.iter().enumerate().map(|(i, &var)| {
            div()
                .id((prefix, i))
                .px_1p5()
                .py(px(2.))
                .rounded(px(RADIUS_XS))
                .bg(ui.accent_soft)
                .border_1()
                .border_color(UiColors::tint(ui.accent, 0.30))
                .font_family(theme::code_font())
                .text_size(px(10.5))
                .text_color(ui.accent_text)
                .cursor_pointer()
                .hover(move |s| s.bg(ui.accent).text_color(ui.on_accent))
                .tooltip(ui::tooltip(tr("Copy variable"), None))
                .child(var)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(var.to_string()));
                }))
        }))
}
