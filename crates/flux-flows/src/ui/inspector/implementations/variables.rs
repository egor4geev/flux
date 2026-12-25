use flux_flow::{Flow, NodeKind};
use serde_json::Value;

/// Extracts top-level template placeholders (`{{prefix.key}}`) from a JSON object for clickable
/// insertion chips in the Inspector's "Data" tab.
pub(in crate::ui::inspector) fn extract_template_vars(prefix: &str, value: &Value) -> Vec<String> {
    let Some(obj) = value.as_object() else {
        return Vec::new();
    };
    obj.keys()
        .take(10)
        .map(|k| format!("{{{{{prefix}.{k}}}}}"))
        .collect()
}

/// Caps displayed step JSON so huge tool outputs never stall Inspector renders.
pub(in crate::ui::inspector) fn truncate_json_display(pretty: &str) -> String {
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

pub(in crate::ui::inspector) fn flow_template_vars(flow: &Flow) -> &'static [&'static str] {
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

pub(in crate::ui::inspector) fn flow_field_hints(flow: &Flow) -> &'static [&'static str] {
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
