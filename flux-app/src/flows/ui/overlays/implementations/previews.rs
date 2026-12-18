use std::collections::BTreeMap;

use flux_flow::{Flow, NodeKind};
use gpui::App;

use crate::flows::ui::editor::plugin_short_name;
use crate::i18n::{tr, trf};

pub(in crate::flows::ui::overlays) fn selected_flow_reserves(
    flow: Option<&Flow>,
) -> BTreeMap<String, u8> {
    let mut map = BTreeMap::new();
    let Some(flow) = flow else {
        return map;
    };
    for node in &flow.nodes {
        if let NodeKind::QuotaRouter(cfg) = &node.kind {
            for cand in &cfg.agents {
                map.entry(cand.agent_id.clone())
                    .or_insert(cand.reserve_5h_pct);
            }
        }
    }
    map
}

pub(in crate::flows::ui::overlays) fn flow_source_tags(flow: &Flow, cx: &App) -> Vec<String> {
    let mut tags = Vec::new();
    let mut push_unique = |s: String| {
        if !tags.contains(&s) {
            tags.push(s);
        }
    };
    for node in &flow.nodes {
        match &node.kind {
            NodeKind::Trigger(cfg) => push_unique(plugin_short_name(&cfg.plugin_id, cx)),
            NodeKind::PluginAction(cfg) => push_unique(plugin_short_name(&cfg.plugin_id, cx)),
            NodeKind::Agent(cfg) => match &cfg.agent {
                flux_flow::AgentSelection::Specific { agent_id } => push_unique(agent_id.clone()),
                flux_flow::AgentSelection::FromRouter => push_unique(tr("Agents").to_string()),
            },
            _ => {}
        }
    }
    tags.truncate(3);
    tags
}

pub(in crate::flows::ui::overlays) fn relative_time_label(age_secs: u64) -> String {
    if age_secs < 45 {
        tr("just now").to_string()
    } else if age_secs < 3600 {
        let mins = (age_secs / 60).max(1);
        trf("{0} min ago", &[&mins.to_string()])
    } else if age_secs < 86_400 {
        let hours = age_secs / 3600;
        trf("{0} h ago", &[&hours.to_string()])
    } else {
        let days = age_secs / 86_400;
        trf("{0} d ago", &[&days.to_string()])
    }
}

pub(in crate::flows::ui::overlays) fn truncate_preview(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    for _ in 0..max_chars {
        match chars.next() {
            Some(c) => out.push(c),
            None => return out,
        }
    }
    if chars.next().is_some() {
        out.push('…');
    }
    out
}
