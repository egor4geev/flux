//! Model classes of Agent blocks (Automations): «Fast» and «Strong» instead of a model id. A
//! router picks the agent only when the run gets there, so a block after it can't name one of the
//! agent's models — it names a class, and the step starts on that agent's model of the class.

use std::collections::HashSet;

use flux_agent::ModelOption;
use flux_flow::{Flow, NodeId, NodeKind};
use gpui::App;

use crate::i18n::tr;

/// The agent's fast everyday model: quick replies, classification, routing.
pub(crate) const MODEL_FAST: &str = "@fast";
/// The agent's strongest everyday model: analysis, code.
pub(crate) const MODEL_STRONG: &str = "@strong";

/// Whether an Agent block's `model` names a class rather than a model.
pub(crate) fn is_model_class(model: &str) -> bool {
    model == MODEL_FAST || model == MODEL_STRONG
}

/// The class's name in the inspector and on the canvas.
pub(crate) fn class_label(model: &str) -> Option<&'static str> {
    match model {
        MODEL_FAST => Some(tr("Fast")),
        MODEL_STRONG => Some(tr("Strong")),
        _ => None,
    }
}

/// Whether a limits router runs before `node` on some path: a block pinned to one agent then
/// ignores the router's choice.
pub(crate) fn router_upstream(flow: &Flow, node: &NodeId) -> bool {
    let mut seen = HashSet::new();
    let mut queue = vec![node.clone()];
    while let Some(id) = queue.pop() {
        for edge in flow.edges.iter().filter(|edge| edge.to == id) {
            if !seen.insert(edge.from.clone()) {
                continue;
            }
            let router = flow
                .nodes
                .iter()
                .any(|n| n.id == edge.from && matches!(n.kind, NodeKind::QuotaRouter(_)));
            if router {
                return true;
            }
            queue.push(edge.from.clone());
        }
    }
    false
}

/// An agent's models of a class, best first, by the ids its checks list.
fn class_models(agent_id: &str, class: &str) -> &'static [&'static str] {
    match (agent_id, class) {
        ("claude", MODEL_FAST) => &["haiku", "sonnet"],
        ("claude", MODEL_STRONG) => &["opus"],
        ("gemini", MODEL_FAST) => &["gemini-4-hydrogen", "gemini-3.8-flash", "gemini-4-carbon"],
        ("gemini", MODEL_STRONG) => &["gemini-4-neon"],
        ("chatgpt", MODEL_FAST) => &[
            "gpt-6-luna",
            "gpt-6.2-sol",
            "gpt-5.6-luna",
            "gpt-6.1-sol",
            "gpt-6-sol",
        ],
        ("chatgpt", MODEL_STRONG) => &["gpt-6.3-astra", "gpt-6.2-astra", "gpt-6-astra"],
        _ => &[],
    }
}

/// What a step of an Agent block starts with on its agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StepModel {
    pub model: Option<String>,
    pub effort: Option<String>,
    /// The model has no effort levels: no effort is passed, not even the settings' one.
    pub no_efforts: bool,
}

/// The model and effort of a step on `agent_id`: a class becomes the agent's model of that class
/// its last check listed (none — the agent's own settings); an effort the model doesn't offer is
/// dropped.
pub(crate) fn resolve_step_model(
    agent_id: &str,
    model: Option<&str>,
    effort: Option<&str>,
    cx: &App,
) -> StepModel {
    let config = crate::base::settings::agent_config(agent_id, cx);
    let models = crate::agents::cached_agent_state(agent_id, config.path.as_deref())
        .map(|state| state.models)
        .unwrap_or_default();
    resolve_in(agent_id, model, effort, &models)
}

fn resolve_in(
    agent_id: &str,
    model: Option<&str>,
    effort: Option<&str>,
    models: &[ModelOption],
) -> StepModel {
    let listed = |id: &str| models.iter().find(|m| !m.disabled && m.id == id);
    let model = match model {
        Some(class) if is_model_class(class) => class_models(agent_id, class)
            .iter()
            .find(|id| listed(id).is_some())
            .map(|id| id.to_string()),
        other => other.map(str::to_string),
    };
    // A model the check didn't list keeps the block's effort: the agent decides.
    let efforts: Option<Vec<&str>> = model
        .as_deref()
        .and_then(listed)
        .map(|m| m.efforts.iter().map(|e| e.id.as_str()).collect());
    let effort = effort
        .filter(|effort| efforts.as_ref().is_none_or(|ids| ids.contains(effort)))
        .map(str::to_string);
    StepModel {
        model,
        effort,
        no_efforts: efforts.is_some_and(|ids| ids.is_empty()),
    }
}

#[cfg(test)]
mod tests {
    use flux_agent::EffortOption;

    use super::*;

    fn model(id: &str, efforts: &[&str]) -> ModelOption {
        ModelOption {
            id: id.into(),
            display_name: id.into(),
            description: String::new(),
            resolved: None,
            efforts: efforts
                .iter()
                .map(|e| EffortOption {
                    id: e.to_string(),
                    name: e.to_string(),
                })
                .collect(),
            disabled: false,
            supports_auto_mode: false,
        }
    }

    fn claude() -> Vec<ModelOption> {
        vec![
            model("opus", &["low", "medium", "high", "xhigh", "max"]),
            model("sonnet", &["low", "medium", "high"]),
            model("haiku", &[]),
        ]
    }

    #[test]
    fn classes_become_the_agents_models() {
        let strong = resolve_in("claude", Some(MODEL_STRONG), Some("high"), &claude());
        assert_eq!(strong.model.as_deref(), Some("opus"));
        assert_eq!(strong.effort.as_deref(), Some("high"));
        assert!(!strong.no_efforts);

        let fast = resolve_in("claude", Some(MODEL_FAST), Some("low"), &claude());
        assert_eq!(fast.model.as_deref(), Some("haiku"));
        assert_eq!(fast.effort, None);
        assert!(fast.no_efforts);

        let gemini = vec![
            model("gemini-4-neon", &["low", "high", "xhigh"]),
            model("gemini-4-hydrogen", &["low", "medium"]),
        ];
        let fast = resolve_in("gemini", Some(MODEL_FAST), Some("high"), &gemini);
        assert_eq!(fast.model.as_deref(), Some("gemini-4-hydrogen"));
        assert_eq!(fast.effort, None);
        assert!(!fast.no_efforts);

        let chatgpt = vec![
            model("gpt-6.3-astra", &["low", "medium", "high", "xhigh", "max"]),
            model("gpt-6.2-sol", &["low", "medium", "high"]),
            model("gpt-6-luna", &["low", "medium", "high"]),
        ];
        let fast = resolve_in("chatgpt", Some(MODEL_FAST), Some("low"), &chatgpt);
        assert_eq!(fast.model.as_deref(), Some("gpt-6-luna"));
        assert_eq!(fast.effort.as_deref(), Some("low"));
        assert!(!fast.no_efforts);

        let strong = resolve_in("chatgpt", Some(MODEL_STRONG), Some("xhigh"), &chatgpt);
        assert_eq!(strong.model.as_deref(), Some("gpt-6.3-astra"));
        assert_eq!(strong.effort.as_deref(), Some("xhigh"));
        assert!(!strong.no_efforts);

        // Fallback when luna is absent.
        let without_luna = vec![model("gpt-6.2-sol", &["low", "medium", "high"])];
        let fast = resolve_in("chatgpt", Some(MODEL_FAST), Some("high"), &without_luna);
        assert_eq!(fast.model.as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(fast.effort.as_deref(), Some("high"));
    }

    #[test]
    fn unknown_class_models_fall_back_to_settings() {
        // Never checked, or an agent without known classes: its own settings' model.
        let none = resolve_in("claude", Some(MODEL_STRONG), Some("high"), &[]);
        assert_eq!(none.model, None);
        assert_eq!(none.effort.as_deref(), Some("high"));
        let other = resolve_in("qwen", Some(MODEL_FAST), None, &claude());
        assert_eq!(other.model, None);
    }

    #[test]
    fn plain_models_pass_through() {
        let opus = resolve_in("claude", Some("opus"), Some("max"), &claude());
        assert_eq!(opus.model.as_deref(), Some("opus"));
        assert_eq!(opus.effort.as_deref(), Some("max"));
        let haiku = resolve_in("claude", Some("haiku"), Some("max"), &claude());
        assert_eq!(haiku.effort, None);
        assert!(haiku.no_efforts);
        let unlisted = resolve_in("claude", Some("claude-opus-9"), Some("max"), &claude());
        assert_eq!(unlisted.effort.as_deref(), Some("max"));
        assert!(!unlisted.no_efforts);
        let settings = resolve_in("claude", None, None, &claude());
        assert_eq!(settings.model, None);
        assert!(!settings.no_efforts);
    }
}
