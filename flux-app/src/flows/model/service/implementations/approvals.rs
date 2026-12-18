use std::sync::Arc;

use flux_flow::{ApprovalSummary, EngineSnapshot, Flow, FlowId};
use flux_plugin::api::events::Event as PluginEvent;
use flux_plugin::automation::{
    self as plugin_auto, ApprovalItem, AutomationEvent, FlowNotice, NoticeKind as PluginNoticeKind,
};
use flux_plugin::registry::PluginEntry;
use gpui::App;

use crate::flows::model::service::{flow_grants, global};
use crate::i18n::{tr, trn};

/// Settles `flow.private_targets` (and so `flow.private`) when it is saved (API 0.9): the ids the
/// window marked, plus the saved version's (an edit or the builder's rewrite never drops privacy by
/// leaving the list out), plus every bound target its plugin offers as private right now — then
/// only those still bound somewhere in the flow are kept.
pub(in crate::flows::model::service) fn keep_private_targets(
    existing: Option<&Flow>,
    flow: &mut Flow,
    cx: &App,
) {
    let offered_private: Vec<String> = flow_grants(flow, cx)
        .iter()
        .flat_map(|(plugin, targets)| {
            plugin_auto::targets_for(plugin)
                .into_iter()
                .filter(|t| t.private && targets.contains(&t.id))
                .map(|t| t.id)
        })
        .collect();
    merge_private_targets(existing, flow, offered_private);
}

/// [`keep_private_targets`] without the plugins: `offered_private` are the bound ids their
/// plugins offer as private.
fn merge_private_targets(existing: Option<&Flow>, flow: &mut Flow, offered_private: Vec<String>) {
    let saved = existing
        .map(|old| old.private_targets.clone())
        .unwrap_or_default();
    for id in saved.into_iter().chain(offered_private) {
        if !flow.private_targets.contains(&id) {
            flow.private_targets.push(id);
        }
    }
    flow.sync_private_targets();
}

/// A plugin's entry: its running service's, else a window's.
pub(in crate::flows::model::service) fn plugin_entry(
    plugin: &str,
    cx: &App,
) -> Option<Arc<PluginEntry>> {
    crate::plugins::plugin_services::service_entry(plugin, cx).or_else(|| {
        crate::plugins::tools::window_running(plugin, cx)
            .and_then(|store| store.upgrade())
            .and_then(|store| store.read(cx).plugin(plugin).map(|p| p.entry.clone()))
    })
}

/// Whether the running plugin is built for API 0.9 or later: older ones can't resolve a private
/// approval.
pub(in crate::flows::model::service) fn plugin_takes_private_approvals(
    plugin: &str,
    cx: &App,
) -> bool {
    plugin_entry(plugin, cx).is_some_and(|entry| entry.manifest.supports_chat_automations())
}

/// Sends an event to the plugin's service, or to a window's instance when it has none.
pub(in crate::flows::model::service) fn send_to_plugin(
    plugin: &str,
    event: PluginEvent,
    cx: &App,
) -> bool {
    if crate::plugins::plugin_services::send_to(plugin, event.clone(), cx) {
        return true;
    }
    let Some(store) = crate::plugins::tools::window_running(plugin, cx).and_then(|s| s.upgrade())
    else {
        return false;
    };
    store.read(cx).send_to(plugin, event);
    true
}

/// A plugin's service started (again): it gets the private approvals that wait for it.
pub(crate) fn service_started(plugin: &str, cx: &mut App) {
    if let Some(model) = global(cx) {
        model.update(cx, |model, cx| {
            model.redeliver_private_approvals(plugin, cx)
        });
    }
}

pub(in crate::flows::model::service) fn flow_name_of<'a>(
    snapshot: &'a EngineSnapshot,
    flow_id: &'a FlowId,
) -> &'a str {
    snapshot
        .flows
        .iter()
        .find(|f| &f.id == flow_id)
        .map_or(flow_id.as_str(), |f| f.name.as_str())
}

pub(in crate::flows::model::service) fn to_plugin_approval(
    approval: &ApprovalSummary,
    snapshot: &EngineSnapshot,
) -> ApprovalItem {
    ApprovalItem {
        id: approval.approval_id.clone(),
        flow_id: approval.flow_id.0.clone(),
        flow_name: flow_name_of(snapshot, &approval.flow_id).to_string(),
        run_id: approval.run_id.0.clone(),
        title: approval.title.clone(),
        target: approval.target.clone(),
        draft_text: approval.draft_text.clone(),
        allow_edit: approval.allow_edit,
        tainted: approval.tainted,
        created_at_unix: approval.created_at_unix,
        expires_at_unix: approval.expires_at_unix,
    }
}

/// Anonymized reminder sent to remote watchers (`flux.remote`) when one or more hidden-chat
/// approvals are waiting: carries no draft text, chat title, handle, or flow id.
///
/// Uses `NoticeKind::Paused` so existing `Flux Remote` builds post it directly in «General»
/// (`NoticeKind::ApprovalNeeded` is suppressed there to avoid duplicating interactive cards).
pub(in crate::flows::model::service) fn private_approval_notice(count: usize) -> FlowNotice {
    FlowNotice {
        kind: PluginNoticeKind::Paused,
        flow_id: None,
        title: private_approval_title(count),
        body: tr(
            "Open the hidden chat in FluxGram after entering your passphrase to send or reject.",
        )
        .to_string(),
        digest_id: None,
    }
}

/// Shared localized title for anonymized hidden-chat approval indicators in Pulse and remote bot.
pub(crate) fn private_approval_title(count: usize) -> String {
    if count <= 1 {
        tr("Approval waiting in a hidden chat").to_string()
    } else {
        trn(
            count,
            "{n} approval waiting in hidden chats",
            "{n} approvals waiting in hidden chats",
        )
    }
}

/// Events replayed to an automation watcher when it attaches (`Watch(true)`) or when persisted
/// approvals finish loading: every non-private approval card, plus a single anonymized reminder
/// if any hidden-chat approvals are waiting.
pub(in crate::flows::model::service) fn watcher_replay_events(
    snapshot: &EngineSnapshot,
) -> Vec<AutomationEvent> {
    let mut events: Vec<AutomationEvent> = snapshot
        .pending_approvals
        .iter()
        .map(|approval| AutomationEvent::Approval(to_plugin_approval(approval, snapshot)))
        .collect();
    if !snapshot.private_approvals.is_empty() {
        events.push(AutomationEvent::Notice(private_approval_notice(
            snapshot.private_approvals.len(),
        )));
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::model::service::FlowsModel;
    use flux_flow::{NodeId, RunId};

    fn flow(chat_filter: &[&str], action_chat: &str) -> Flow {
        serde_json::from_value(serde_json::json!({
            "id": "f",
            "name": "f",
            "nodes": [
                { "id": "t", "title": "t", "kind": { "type": "trigger",
                    "plugin_id": "flux.fluxgram", "trigger_id": "new-message",
                    "settings": { "filter": { "chat": chat_filter } } } },
                { "id": "a", "title": "a", "kind": { "type": "plugin_action",
                    "plugin_id": "flux.fluxgram", "tool_name": "send_message",
                    "arguments_template": { "chat": action_chat, "text": "hi" },
                    "write": true, "target_arg_field": "chat" } }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn private_targets_survive_a_rewrite_that_still_binds_them() {
        let mut saved = flow(&["hidden:a"], "{{trigger.chat}}");
        saved.private_targets = vec!["hidden:a".into()];
        saved.private = true;

        // The builder's rewrite leaves the list out but still binds the handle.
        let mut rewrite = flow(&["hidden:a", "1:-100"], "{{trigger.chat}}");
        merge_private_targets(Some(&saved), &mut rewrite, Vec::new());
        assert_eq!(rewrite.private_targets, ["hidden:a"]);
        assert!(rewrite.private);

        // Unbound everywhere: the flow is no longer private.
        let mut unbound = flow(&["1:-100"], "{{trigger.chat}}");
        merge_private_targets(Some(&saved), &mut unbound, Vec::new());
        assert!(unbound.private_targets.is_empty());
        assert!(!unbound.private);

        // Still bound by an action's literal target only.
        let mut by_action = flow(&["1:-100"], "hidden:a");
        merge_private_targets(Some(&saved), &mut by_action, Vec::new());
        assert!(by_action.private);

        // A bound target its plugin offers as private makes a new flow private.
        let mut fresh = flow(&["hidden:b"], "{{trigger.chat}}");
        merge_private_targets(None, &mut fresh, vec!["hidden:b".into()]);
        assert_eq!(fresh.private_targets, ["hidden:b"]);
        assert!(fresh.private);
    }

    #[test]
    fn watcher_replay_emits_pending_cards_and_masked_hidden_notice() {
        let mut snap = FlowsModel::empty_snapshot();
        snap.flows.push(flow(&["1:-100"], "{{trigger.chat}}"));
        snap.pending_approvals.push(ApprovalSummary {
            approval_id: "appr-open".into(),
            run_id: RunId::new("run-1"),
            flow_id: FlowId::from("f"),
            node_id: NodeId::from("a"),
            title: "Reply".into(),
            channel: "Telegram".into(),
            target: Some("1:-100".into()),
            draft_text: "Public draft".into(),
            allow_edit: true,
            reason: "node".into(),
            created_at_unix: 100,
            expires_at_unix: None,
            agent_id: None,
            tainted: false,
            private: false,
            plugin_id: Some("flux.fluxgram".into()),
        });
        snap.private_approvals.push(ApprovalSummary {
            approval_id: "appr-priv".into(),
            run_id: RunId::new("run-2"),
            flow_id: FlowId::from("secret-flow"),
            node_id: NodeId::from("a"),
            title: "Secret Sender".into(),
            channel: "Telegram".into(),
            target: Some("hidden:xyz".into()),
            draft_text: "TOP_SECRET_DRAFT".into(),
            allow_edit: false,
            reason: "node".into(),
            created_at_unix: 101,
            expires_at_unix: None,
            agent_id: None,
            tainted: false,
            private: true,
            plugin_id: Some("flux.fluxgram".into()),
        });

        let events = watcher_replay_events(&snap);
        assert_eq!(events.len(), 2);
        match &events[0] {
            AutomationEvent::Approval(item) => {
                assert_eq!(item.id, "appr-open");
                assert_eq!(item.draft_text, "Public draft");
            }
            other => panic!("expected regular approval first, got {other:?}"),
        }
        match &events[1] {
            AutomationEvent::Notice(notice) => {
                assert_eq!(notice.kind, PluginNoticeKind::Paused);
                assert!(notice.flow_id.is_none());
                assert!(notice.digest_id.is_none());
                assert!(!notice.title.contains("Secret Sender"));
                assert!(!notice.title.contains("TOP_SECRET_DRAFT"));
                assert!(!notice.body.contains("hidden:xyz"));
                assert!(!notice.body.contains("TOP_SECRET_DRAFT"));
            }
            other => panic!("expected masked notice second, got {other:?}"),
        }
    }
}
