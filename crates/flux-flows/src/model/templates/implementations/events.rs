use flux_flow::{EventSource, Flow, NodeKind, TriggerEvent};
use serde_json::json;

use flux_base::i18n::tr;

/// Builds a synthetic [`TriggerEvent`] matching the first trigger node of `flow` for "Dry Run"
/// ("Тестовый прогон").
pub(crate) fn synthetic_event_for_flow(
    flow: &Flow,
    sample_text: &str,
    now_unix: u64,
) -> TriggerEvent {
    let trigger = flow.nodes.iter().find_map(|node| match &node.kind {
        NodeKind::Trigger(cfg) => Some(cfg),
        _ => None,
    });
    let plugin_id = trigger.map_or("flux.fluxgram", |t| t.plugin_id.as_str());
    let trigger_id = trigger.map_or("mention", |t| t.trigger_id.as_str());
    let trimmed = sample_text.trim();

    if plugin_id == flux_flow::TIMER_PLUGIN_ID {
        let schedule = trigger
            .map(|c| c.settings.clone())
            .unwrap_or_else(|| json!({}));
        return TriggerEvent {
            scope: Default::default(),
            event_id: format!("dry-run:{now_unix}"),
            plugin_id: plugin_id.into(),
            trigger_id: trigger_id.into(),
            created_at_unix: now_unix,
            source: EventSource::System,
            is_self_echo: false,
            origin_target: Some(flow.id.0.clone()),
            label: tr("Schedule").to_string(),
            payload: json!({
                "fired_at": now_unix,
                "trigger_id": trigger_id,
                "schedule": schedule,
                "text": trimmed,
            }),
            attachments: Vec::new(),
        };
    }

    if plugin_id == "flux.yandex" {
        let comment = if trimmed.is_empty() {
            "@user Could you check the status of this task before the release?"
        } else {
            trimmed
        };
        TriggerEvent {
            scope: Default::default(),
            event_id: format!("dry-run:{now_unix}"),
            plugin_id: plugin_id.into(),
            trigger_id: trigger_id.into(),
            created_at_unix: now_unix,
            source: EventSource::OtherPerson,
            is_self_echo: false,
            origin_target: Some("DEMO-42".into()),
            label: "DEMO-42".into(),
            payload: json!({
                "key": "DEMO-42",
                "summary": "Check release readiness",
                "queue": "DEMO",
                "status": "In Progress",
                "author": "Colleague",
                "comment_id": "dry-1",
                "comment_text": comment,
                "url": "https://tracker.yandex.ru/DEMO-42",
            }),
            attachments: Vec::new(),
        }
    } else {
        let text = if trimmed.is_empty() {
            "Hey, could you confirm whether today's deploy is still on track?"
        } else {
            trimmed
        };
        TriggerEvent {
            scope: Default::default(),
            event_id: format!("dry-run:{now_unix}"),
            plugin_id: plugin_id.into(),
            trigger_id: trigger_id.into(),
            created_at_unix: now_unix,
            source: EventSource::OtherPerson,
            is_self_echo: false,
            origin_target: Some("demo:1001".into()),
            label: "Team Chat".into(),
            payload: json!({
                "chat": "demo:1001",
                "chat_title": "Team Chat",
                "chat_kind": "group",
                "message_id": "dry-1",
                "sender": "Alex",
                "text": text,
                "is_mention": trigger_id == "mention",
                "is_direct": trigger_id == "direct-message",
            }),
            attachments: Vec::new(),
        }
    }
}

/// Lists trigger ID choices for a known plugin ID so the form editor can render clean selector
/// chips instead of raw IDs.
pub(crate) fn trigger_choices_for_plugin(
    plugin_id: &str,
) -> &'static [(&'static str, &'static str)] {
    match plugin_id {
        "flux.fluxgram" => &[
            ("mention", "Mention"),
            ("direct-message", "Direct message"),
            ("new-message", "Any message"),
        ],
        "flux.yandex" => &[
            ("summoned", "Summoned"),
            ("assigned", "Assigned to me"),
            ("board-update", "Board updated"),
        ],
        "flux.timer" => &[("interval", "Interval"), ("cron", "Cron")],
        _ => &[],
    }
}
