use std::collections::HashSet;

use flux_flow::{
    Flow, FlowScope, FluxOpConfig, Node, NodeId, NodeKind, PluginActionConfig, SandboxProfile,
    TIMER_CRON_TRIGGER, TIMER_PLUGIN_ID, validate_timer_settings,
};
use serde_json::Value;

use crate::model::issues::{FlowIssue, FlowIssueKind};

/// Everything to fix in `flow`, in the order of its blocks. `plugin_off` gives the name of a
/// plugin that can't work now, `required` tells whether an action's field must have a value.
pub(crate) fn flow_issues(
    flow: &Flow,
    plugin_off: impl Fn(&str) -> Option<String>,
    required: impl Fn(&PluginActionConfig, &str) -> bool,
) -> Vec<FlowIssue> {
    let mut issues = Vec::new();
    if !flow.nodes.is_empty()
        && !flow
            .nodes
            .iter()
            .any(|node| matches!(node.kind, NodeKind::Trigger(_)))
    {
        issues.push(FlowIssue {
            node: None,
            kind: FlowIssueKind::NoTrigger,
        });
    }
    for node in &flow.nodes {
        issues.extend(
            node_issues(flow, node, &plugin_off, &required)
                .into_iter()
                .map(|kind| FlowIssue {
                    node: Some(node.id.clone()),
                    kind,
                }),
        );
    }
    issues
}

fn node_issues(
    flow: &Flow,
    node: &Node,
    plugin_off: &impl Fn(&str) -> Option<String>,
    required: &impl Fn(&PluginActionConfig, &str) -> bool,
) -> Vec<FlowIssueKind> {
    let mut found = Vec::new();
    if !matches!(node.kind, NodeKind::Trigger(_)) && !flow.edges.iter().any(|e| e.to == node.id) {
        found.push(FlowIssueKind::NotConnected);
    }
    match &node.kind {
        NodeKind::Trigger(cfg) if cfg.plugin_id == TIMER_PLUGIN_ID => {
            if validate_timer_settings(&cfg.trigger_id, &cfg.settings).is_err() {
                found.push(if cfg.trigger_id == TIMER_CRON_TRIGGER {
                    FlowIssueKind::BadCron
                } else {
                    FlowIssueKind::BadInterval
                });
            }
        }
        NodeKind::Trigger(cfg) => {
            found.extend(plugin_off(&cfg.plugin_id).map(FlowIssueKind::PluginOff));
        }
        NodeKind::QuotaRouter(cfg) if cfg.agents.is_empty() => found.push(FlowIssueKind::NoAgents),
        NodeKind::Agent(cfg) => {
            if cfg.prompt.trim().is_empty() {
                found.push(FlowIssueKind::NoPrompt);
            }
            if cfg.sandbox == SandboxProfile::WorktreeCode
                && !above(flow, &node.id, |kind| {
                    matches!(kind, NodeKind::FluxOp(FluxOpConfig::GitWorktree { .. }))
                })
            {
                found.push(FlowIssueKind::NoWorktreeAbove);
            }
        }
        NodeKind::FluxOp(FluxOpConfig::ProjectCheck { command, .. })
            if command.trim().is_empty() =>
        {
            found.push(FlowIssueKind::NoCommand);
        }
        NodeKind::FluxOp(FluxOpConfig::RouteProjectGroup)
            if !matches!(flow.scope, FlowScope::ProjectGroup { .. }) =>
        {
            found.push(FlowIssueKind::NoProjectGroup);
        }
        NodeKind::PluginAction(cfg) => {
            found.extend(plugin_off(&cfg.plugin_id).map(FlowIssueKind::PluginOff));
            found.extend(
                empty_field(cfg, required).map(|field| FlowIssueKind::EmptyField(field.clone())),
            );
            if mentions(&cfg.arguments_template, "{{approved.")
                && !above(flow, &node.id, |kind| matches!(kind, NodeKind::Approval(_)))
            {
                found.push(FlowIssueKind::NoApprovalAbove);
            }
        }
        _ => {}
    }
    found
}

fn empty_field<'a>(
    cfg: &'a PluginActionConfig,
    required: &impl Fn(&PluginActionConfig, &str) -> bool,
) -> Option<&'a String> {
    cfg.arguments_template
        .as_object()?
        .iter()
        .find(|(name, value)| {
            value.as_str().is_some_and(|text| text.trim().is_empty()) && required(cfg, name)
        })
        .map(|(name, _)| name)
}

/// Whether any text inside `value` contains `needle`.
fn mentions(value: &Value, needle: &str) -> bool {
    match value {
        Value::String(text) => text.contains(needle),
        Value::Array(items) => items.iter().any(|item| mentions(item, needle)),
        Value::Object(fields) => fields.values().any(|field| mentions(field, needle)),
        _ => false,
    }
}

/// Whether a block matching `wanted` runs before `start` on some path.
fn above(flow: &Flow, start: &NodeId, wanted: impl Fn(&NodeKind) -> bool) -> bool {
    let mut seen: HashSet<&NodeId> = HashSet::new();
    let mut queue = vec![start];
    while let Some(id) = queue.pop() {
        for edge in flow.edges.iter().filter(|edge| &edge.to == id) {
            if !seen.insert(&edge.from) {
                continue;
            }
            if flow.node(&edge.from).is_some_and(|node| wanted(&node.kind)) {
                return true;
            }
            queue.push(&edge.from);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::templates::{TemplateKind, create_blank_flow, create_template_flow};
    use flux_flow::EdgeId;
    use serde_json::json;

    fn kinds(flow: &Flow) -> Vec<FlowIssueKind> {
        flow_issues(flow, |_| None, |_, _| true)
            .into_iter()
            .map(|issue| issue.kind)
            .collect()
    }

    fn node(id: &str, kind: serde_json::Value) -> Node {
        serde_json::from_value(json!({
            "id": id, "title": id, "position": { "x": 0.0, "y": 0.0 }, "kind": kind
        }))
        .unwrap()
    }

    fn connect(flow: &mut Flow, from: &str, to: &str) {
        flow.edges.push(flux_flow::Edge {
            id: EdgeId::from(format!("{from}-{to}").as_str()),
            from: NodeId::from(from),
            from_port: "out".into(),
            to: NodeId::from(to),
            to_port: "in".into(),
            label: None,
        });
    }

    #[test]
    fn the_templates_have_nothing_to_fix_and_an_empty_flow_neither() {
        for kind in [TemplateKind::TelegramResponder, TemplateKind::TrackerSummon] {
            assert_eq!(
                kinds(&create_template_flow(kind, &[], None, &["claude".into()])),
                [],
                "{kind:?}"
            );
        }
        assert_eq!(kinds(&create_blank_flow(&[], None)), []);
    }

    #[test]
    fn a_plugin_that_is_off_is_named_on_each_of_its_blocks() {
        let flow = create_template_flow(
            TemplateKind::TelegramResponder,
            &[],
            None,
            &["claude".into()],
        );
        let issues = flow_issues(
            &flow,
            |id| (id == "flux.fluxgram").then(|| "FluxGram".to_string()),
            |_, _| true,
        );
        assert!(issues.len() >= 2, "{issues:?}");
        assert!(issues.iter().all(|issue| {
            issue.kind == FlowIssueKind::PluginOff("FluxGram".into()) && !issue.blocks_start()
        }));
    }

    #[test]
    fn a_code_agent_wants_a_worktree_anywhere_above_it() {
        let agent = json!({ "type": "agent", "sandbox": "worktree_code", "prompt": "Fix it" });
        let mut flow = create_blank_flow(&[], None);
        flow.nodes = vec![node("agent", agent)];
        assert_eq!(
            kinds(&flow),
            [
                FlowIssueKind::NoTrigger,
                FlowIssueKind::NotConnected,
                FlowIssueKind::NoWorktreeAbove
            ]
        );
        flow.nodes.push(node(
            "tree",
            json!({ "type": "flux_op", "op": "git_worktree", "branch_template": "x" }),
        ));
        flow.nodes.push(node(
            "check",
            json!({ "type": "flux_op", "op": "project_check", "command": " " }),
        ));
        connect(&mut flow, "tree", "check");
        connect(&mut flow, "check", "agent");
        // A cycle in a damaged file must not hang the search.
        connect(&mut flow, "agent", "tree");
        assert_eq!(
            kinds(&flow),
            [FlowIssueKind::NoTrigger, FlowIssueKind::NoCommand]
        );
    }

    #[test]
    fn a_broken_schedule_keeps_the_flow_from_starting() {
        let mut flow = create_blank_flow(&[], None);
        flow.nodes = vec![node(
            "timer",
            json!({
                "type": "trigger", "plugin_id": TIMER_PLUGIN_ID, "trigger_id": TIMER_CRON_TRIGGER,
                "settings": { "cron": "0 9 *" }
            }),
        )];
        let issues = flow_issues(&flow, |_| None, |_, _| true);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].kind, FlowIssueKind::BadCron);
        assert!(issues[0].blocks_start());
    }
}
