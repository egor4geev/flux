use flux_flow::{Flow, NodeKind};
use flux_plugin::automation::AutomationTarget;
use gpui::App;
use serde_json::{Map, Value};

use crate::flows::model::catalog::trigger_target;
use crate::flows::model::targets::{BoundLabel, TargetPickerMode, TargetRow};
use crate::i18n::tr;

/// The ids `settings.filter[field]` binds: a string or an array of strings.
pub(in crate::flows) fn filter_ids(settings: &Value, field: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |v: &str| {
        let v = v.trim();
        if !v.is_empty() && !out.iter().any(|o| o == v) {
            out.push(v.to_string());
        }
    };
    match settings.get("filter").and_then(|f| f.get(field)) {
        Some(Value::String(v)) => push(v),
        Some(Value::Array(values)) => values.iter().filter_map(Value::as_str).for_each(push),
        _ => {}
    }
    out
}

/// `settings` with `filter[field] = ids`; with no ids the key goes, and an empty `filter` with it
/// (never an empty array: that would match nothing). Every other key stays.
pub(in crate::flows) fn with_filter_ids(settings: &Value, field: &str, ids: &[String]) -> Value {
    let mut root = match settings {
        Value::Object(map) => map.clone(),
        _ => Map::new(),
    };
    let mut filter = match root.remove("filter") {
        Some(Value::Object(map)) => map,
        Some(other) if ids.is_empty() => {
            // Not ours to drop: an odd `filter` stays as it was.
            root.insert("filter".into(), other);
            return Value::Object(root);
        }
        _ => Map::new(),
    };
    if ids.is_empty() {
        filter.remove(field);
    } else {
        filter.insert(
            field.to_string(),
            Value::Array(ids.iter().cloned().map(Value::String).collect()),
        );
    }
    if !filter.is_empty() {
        root.insert("filter".into(), Value::Object(filter));
    }
    Value::Object(root)
}

/// How `id` is shown, by the plugin's current targets and the flow's private ids.
pub(in crate::flows) fn bound_label(
    id: &str,
    targets: &[AutomationTarget],
    private_ids: &[String],
) -> BoundLabel {
    if let Some(t) = targets.iter().find(|t| t.id == id) {
        return BoundLabel::Known {
            title: t.title.clone(),
            private: t.private,
        };
    }
    if private_ids.iter().any(|p| p == id) {
        BoundLabel::Hidden
    } else {
        BoundLabel::Unavailable
    }
}

/// The picker's rows for `query`: «From trigger» first (action mode), then the targets whose
/// title or detail contain the query.
pub(in crate::flows) fn picker_rows(
    mode: &TargetPickerMode,
    targets: &[AutomationTarget],
    query: &str,
) -> Vec<TargetRow> {
    let query = query.trim().to_lowercase();
    let mut rows = Vec::new();
    if let TargetPickerMode::Action {
        from_trigger: Some(template),
    } = mode
        && (query.is_empty() || tr("From trigger").to_lowercase().contains(&query))
    {
        rows.push(TargetRow::FromTrigger(template.clone()));
    }
    rows.extend(
        targets
            .iter()
            .filter(|t| {
                query.is_empty()
                    || t.title.to_lowercase().contains(&query)
                    || t.detail
                        .as_deref()
                        .is_some_and(|d| d.to_lowercase().contains(&query))
            })
            .cloned()
            .map(TargetRow::Target),
    );
    rows
}

/// The approval card's channel for a picked target: "<plugin> · <title>", «Hidden chat» for a
/// private one (its real title never reaches the disk).
pub(in crate::flows) fn channel_for(plugin_name: &str, target: &AutomationTarget) -> String {
    let title = if target.private {
        tr("Hidden chat").to_string()
    } else {
        target.title.clone()
    };
    format!("{plugin_name} · {title}")
}

/// The «From trigger» template of an action block of `plugin_id`: offered when the flow's trigger
/// is that plugin's trigger with a target field.
pub(in crate::flows) fn from_trigger_template(
    flow: &Flow,
    plugin_id: &str,
    cx: &App,
) -> Option<String> {
    flow.nodes.iter().find_map(|node| match &node.kind {
        NodeKind::Trigger(cfg) if cfg.plugin_id == plugin_id => {
            trigger_target(plugin_id, &cfg.trigger_id, cx)
                .map(|t| format!("{{{{trigger.{}}}}}", t.field))
        }
        _ => None,
    })
}

/// Merge saved and newly picked private ids before drawing the inspector.
pub(in crate::flows) fn private_ids(flow: &Flow, picks: &[String]) -> Vec<String> {
    let mut ids = flow.private_targets.clone();
    for id in picks {
        if !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    ids
}

/// Toggle a trigger binding and remember private picks when the inspector selects a row.
pub(in crate::flows) fn toggle_target(
    settings: &Value,
    field: &str,
    target: &AutomationTarget,
    picks: &mut Vec<String>,
) -> Vec<String> {
    let mut ids = filter_ids(settings, field);
    if let Some(pos) = ids.iter().position(|id| id == &target.id) {
        ids.remove(pos);
    } else {
        ids.push(target.id.clone());
        if target.private && !picks.contains(&target.id) {
            picks.push(target.id.clone());
        }
    }
    ids
}

/// Resolve the trigger labels and privacy hint before building the inspector chips.
pub(in crate::flows) fn trigger_labels(
    ids: &[String],
    targets: &[AutomationTarget],
    private_ids: &[String],
) -> (Vec<(String, BoundLabel)>, bool) {
    let labels: Vec<(String, BoundLabel)> = ids
        .iter()
        .map(|id| (id.clone(), bound_label(id, targets, private_ids)))
        .collect();
    let any_private = labels.iter().any(|(_, l)| l.is_private());
    (labels, any_private)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn target(id: &str, title: &str, private: bool) -> AutomationTarget {
        AutomationTarget {
            id: id.into(),
            title: title.into(),
            detail: Some("Group · +7".into()),
            open: !private,
            private,
        }
    }

    #[test]
    fn filter_ids_read_a_string_or_an_array() {
        let s = json!({ "filter": { "chat": ["1:-100", " 1:-100 ", "hidden:x"] } });
        assert_eq!(filter_ids(&s, "chat"), ["1:-100", "hidden:x"]);
        assert_eq!(
            filter_ids(&json!({ "filter": { "chat": "1:5" } }), "chat"),
            ["1:5"]
        );
        assert!(filter_ids(&json!({}), "chat").is_empty());
        assert!(filter_ids(&Value::Null, "chat").is_empty());
    }

    #[test]
    fn with_filter_ids_keeps_other_keys_and_never_writes_an_empty_array() {
        let s = json!({ "mode": "fast", "filter": { "kind": "group" } });
        let bound = with_filter_ids(&s, "chat", &["1:-100".into()]);
        assert_eq!(
            bound,
            json!({ "mode": "fast", "filter": { "kind": "group", "chat": ["1:-100"] } })
        );
        // Unbinding the last one drops the key, keeps the rest of `filter`.
        assert_eq!(with_filter_ids(&bound, "chat", &[]), s);
        // An empty `filter` goes with it.
        let only = with_filter_ids(&json!({ "mode": "fast" }), "chat", &["a".into()]);
        assert_eq!(
            with_filter_ids(&only, "chat", &[]),
            json!({ "mode": "fast" })
        );
        // Null settings become an object.
        assert_eq!(
            with_filter_ids(&Value::Null, "chat", &["a".into()]),
            json!({ "filter": { "chat": ["a"] } })
        );
        assert_eq!(with_filter_ids(&Value::Null, "chat", &[]), json!({}));
    }

    #[test]
    fn bound_labels_name_offered_hidden_and_unavailable_targets() {
        let targets = [
            target("1:-100", "Backend", false),
            target("hidden:a", "Anna", true),
        ];
        let private = vec!["hidden:a".to_string(), "hidden:b".to_string()];
        assert_eq!(
            bound_label("1:-100", &targets, &private),
            BoundLabel::Known {
                title: "Backend".into(),
                private: false
            }
        );
        assert!(bound_label("hidden:a", &targets, &private).is_private());
        assert_eq!(
            bound_label("hidden:b", &targets, &private),
            BoundLabel::Hidden
        );
        assert_eq!(
            bound_label("1:7", &targets, &private),
            BoundLabel::Unavailable
        );
        assert!(!BoundLabel::Unavailable.is_private());
    }

    #[test]
    fn picker_rows_search_titles_and_details_and_offer_from_trigger_first() {
        let targets = [
            target("1:-100", "Backend · team", false),
            target("1:101", "Anna", false),
        ];
        let rows = picker_rows(&TargetPickerMode::Trigger, &targets, "back");
        assert_eq!(rows, [TargetRow::Target(targets[0].clone())]);
        assert_eq!(
            picker_rows(&TargetPickerMode::Trigger, &targets, "+7").len(),
            2
        );
        let mode = TargetPickerMode::Action {
            from_trigger: Some("{{trigger.chat}}".into()),
        };
        let rows = picker_rows(&mode, &targets, "");
        assert_eq!(rows[0], TargetRow::FromTrigger("{{trigger.chat}}".into()));
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn a_hidden_chats_channel_never_names_it() {
        assert_eq!(
            channel_for("FluxGram", &target("hidden:a", "Anna", true)),
            format!("FluxGram · {}", tr("Hidden chat"))
        );
        assert_eq!(
            channel_for("FluxGram", &target("1:5", "Oleg", false)),
            "FluxGram · Oleg"
        );
    }

    #[test]
    fn picking_a_private_target_twice_unbinds_it_but_keeps_its_label_hidden() {
        let mut flow = crate::flows::templates::create_blank_flow(&[], None);
        flow.private_targets.push("saved".into());
        let chat = target("hidden:a", "Anna", true);
        let mut picks = Vec::new();
        let ids = toggle_target(&Value::Null, "chat", &chat, &mut picks);
        assert_eq!(ids, ["hidden:a"]);
        let settings = with_filter_ids(&Value::Null, "chat", &ids);
        assert!(toggle_target(&settings, "chat", &chat, &mut picks).is_empty());
        let private = private_ids(&flow, &picks);
        assert_eq!(private, ["saved", "hidden:a"]);
        let (labels, hidden) = trigger_labels(&ids, &[], &private);
        assert!(hidden);
        assert_eq!(labels, [("hidden:a".into(), BoundLabel::Hidden)]);
    }
}
