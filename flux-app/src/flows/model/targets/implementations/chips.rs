use std::collections::HashMap;

use flux_flow::{Flow, NodeKind};
use flux_plugin::automation::AutomationTarget;
use gpui::App;

use crate::flows::model::catalog::trigger_target;
use crate::flows::model::targets::{bound_label, filter_ids};

/// The chip of a node on the canvas: the bound targets of a trigger (the first one's title and
/// «+N»), the picked target of an action block. `None` for «all» or a template.
pub(in crate::flows) fn node_target_chip(
    flow: &Flow,
    kind: &NodeKind,
    targets: &HashMap<String, Vec<AutomationTarget>>,
    cx: &App,
) -> Option<(String, bool)> {
    let (plugin, ids) = match kind {
        NodeKind::Trigger(cfg) => {
            let target = trigger_target(&cfg.plugin_id, &cfg.trigger_id, cx)?;
            (&cfg.plugin_id, filter_ids(&cfg.settings, &target.field))
        }
        NodeKind::PluginAction(cfg) => {
            let field = cfg.target_arg_field.as_deref()?;
            let value = cfg.arguments_template.get(field)?.as_str()?.trim();
            if value.is_empty() || value.contains("{{") {
                return None;
            }
            (&cfg.plugin_id, vec![value.to_string()])
        }
        _ => return None,
    };
    let first = ids.first()?;
    let offered = targets.get(plugin).map(Vec::as_slice).unwrap_or_default();
    let label = bound_label(first, offered, &flow.private_targets);
    let any_private = ids
        .iter()
        .any(|id| bound_label(id, offered, &flow.private_targets).is_private());
    let text = if ids.len() > 1 {
        format!("{} +{}", label.text(), ids.len() - 1)
    } else {
        label.text()
    };
    Some((text, any_private))
}
