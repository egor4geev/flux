use std::collections::{BTreeMap, HashSet};

use flux_flow::{ApprovalMode, NodeKind, PausePolicy, PluginActionConfig, TriggerConfig};
use gpui::App;
use serde_json::Value;

use crate::base::icons::IconName;
use crate::base::theme::UiColors;
use crate::flows::model::catalog::{
    CatalogItem, CatalogTemplate, default_tool_arguments, installed_plugin_entries,
    parse_json_schema_properties,
};
use crate::flows::view::canvas_view::{node_accent_color, node_icon_name};
use crate::i18n::{self, tr, trf};

/// Builds the full grouped block catalog (installed plugin triggers/actions + built-in core blocks).
pub(crate) fn collect_block_catalog(ui: UiColors, cx: &App) -> Vec<(String, Vec<CatalogItem>)> {
    let lang = i18n::lang_code();
    let mut plugin_groups: BTreeMap<String, Vec<CatalogItem>> = BTreeMap::new();
    let mut seen_keys = HashSet::new();

    for entry in installed_plugin_entries(cx) {
        let plugin_id = entry.id().to_string();
        if entry.manifest.triggers.is_empty() && entry.manifest.tools.is_empty() {
            continue;
        }
        let plugin_name = entry.translate(lang, &entry.manifest.name).to_string();
        let group = trf("Plugin · {0}", &[&plugin_name]);
        let list = plugin_groups.entry(group).or_default();

        for trig in &entry.manifest.triggers {
            let key = format!("trigger:{plugin_id}:{}", trig.id);
            if !seen_keys.insert(key.clone()) {
                continue;
            }
            let title = entry.translate(lang, &trig.title).to_string();
            let desc = if trig.description.is_empty() {
                tr("Plugin trigger").to_string()
            } else {
                entry.translate(lang, &trig.description).to_string()
            };
            let preview_kind = NodeKind::Trigger(TriggerConfig {
                plugin_id: plugin_id.clone(),
                trigger_id: trig.id.clone(),
                settings: Value::Null,
                filter_self: true,
                stale_after_secs: 0,
                coalesce_key_path: None,
                pause_policy: PausePolicy::QueueAndRun,
                output_port: "out".into(),
            });
            list.push(CatalogItem {
                id: key,
                title: title.clone(),
                subtitle: desc.clone(),
                source: plugin_name.clone(),
                icon: node_icon_name(&preview_kind),
                color: node_accent_color(&preview_kind, ui),
                is_trigger: true,
                template: CatalogTemplate::PluginTrigger {
                    plugin_id: plugin_id.clone(),
                    trigger_id: trig.id.clone(),
                    title,
                    description: desc,
                },
            });
        }

        for tool in &entry.manifest.tools {
            let key = format!("action:{plugin_id}:{}", tool.name);
            if !seen_keys.insert(key.clone()) {
                continue;
            }
            let title = if tool.title.is_empty() {
                tool.name.clone()
            } else {
                entry.translate(lang, &tool.title).to_string()
            };
            let props = tool
                .schema
                .as_deref()
                .and_then(|p| entry.files.read(p))
                .map(|bytes| parse_json_schema_properties(&bytes))
                .unwrap_or_default();
            let (default_arguments, draft_field) =
                default_tool_arguments(&plugin_id, &tool.name, &props);
            let preview_kind = NodeKind::PluginAction(PluginActionConfig {
                plugin_id: plugin_id.clone(),
                tool_name: tool.name.clone(),
                arguments_template: Value::Null,
                write: tool.write,
                approval: ApprovalMode::RequireApproval,
                target_template: None,
                target_arg_field: tool.target_arg.clone(),
                channel_template: None,
                draft_field: draft_field.clone(),
                output_port: "done".into(),
            });
            let subtitle = if tool.write {
                tr("Plugin write action (with approval by default)").to_string()
            } else {
                tr("Plugin read action").to_string()
            };
            list.push(CatalogItem {
                id: key,
                title: title.clone(),
                subtitle: subtitle.clone(),
                source: plugin_name.clone(),
                icon: node_icon_name(&preview_kind),
                color: node_accent_color(&preview_kind, ui),
                is_trigger: false,
                template: CatalogTemplate::PluginAction {
                    plugin_id: plugin_id.clone(),
                    tool_name: tool.name.clone(),
                    title,
                    description: subtitle,
                    write: tool.write,
                    target_arg: tool.target_arg.clone(),
                    default_arguments,
                    draft_field,
                },
            });
        }
    }

    let mut groups: Vec<(String, Vec<CatalogItem>)> = plugin_groups.into_iter().collect();

    groups.push((
        tr("Triggers").to_string(),
        vec![CatalogItem {
            id: "core:timer".into(),
            title: tr("Schedule / Timer").to_string(),
            subtitle: tr("Runs the workflow periodically on an interval or cron schedule")
                .to_string(),
            source: tr("Schedule").to_string(),
            icon: IconName::Clock,
            color: ui.info,
            is_trigger: true,
            template: CatalogTemplate::TimerTrigger,
        }],
    ));

    groups.push((
        tr("Agents").to_string(),
        vec![
            CatalogItem {
                id: "core:fast-router".into(),
                title: tr("Fast AI Router").to_string(),
                subtitle: tr("Classifies the event in a single turn and routes by branch")
                    .to_string(),
                source: tr("Agents").to_string(),
                icon: IconName::Bolt,
                color: ui.accent,
                is_trigger: false,
                template: CatalogTemplate::FastAiRouter,
            },
            CatalogItem {
                id: "core:agent".into(),
                title: tr("Agent session").to_string(),
                subtitle: tr("Runs an agent in project scope with sandbox rules").to_string(),
                source: tr("Agents").to_string(),
                icon: IconName::Agents,
                color: ui.accent,
                is_trigger: false,
                template: CatalogTemplate::AgentSession,
            },
        ],
    ));

    groups.push((
        tr("Quotas, guards & control").to_string(),
        vec![
            CatalogItem {
                id: "core:quota".into(),
                title: tr("Limits and country").to_string(),
                subtitle: tr("Picks an available agent while keeping quota in reserve").to_string(),
                source: tr("Flux Core").to_string(),
                icon: IconName::Gauge,
                color: ui.orange,
                is_trigger: false,
                template: CatalogTemplate::QuotaRouter,
            },
            CatalogItem {
                id: "core:approval".into(),
                title: tr("Human approval").to_string(),
                subtitle: tr("Pauses the branch and sends a draft card to Pulse & Flux Remote")
                    .to_string(),
                source: tr("Flux Core").to_string(),
                icon: IconName::Shield,
                color: ui.warning,
                is_trigger: false,
                template: CatalogTemplate::HumanApproval,
            },
            CatalogItem {
                id: "core:guard".into(),
                title: tr("Filter & Anti-loop").to_string(),
                subtitle: tr("Limits reply frequency, filters targets, and checks conditions")
                    .to_string(),
                source: tr("Flux Core").to_string(),
                icon: IconName::Filter,
                color: ui.amber,
                is_trigger: false,
                template: CatalogTemplate::AntiLoopGuard,
            },
            CatalogItem {
                id: "core:quiet-hours".into(),
                title: tr("Quiet Hours").to_string(),
                subtitle: tr(
                    "Pauses incoming events during night hours and queues them until morning",
                )
                .to_string(),
                source: tr("Flux Core").to_string(),
                icon: IconName::Moon,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::QuietHoursGuard,
            },
        ],
    ));

    groups.push((
        tr("Notifications & Flux Core").to_string(),
        vec![
            CatalogItem {
                id: "core:notify".into(),
                title: tr("Notification / Flux Remote").to_string(),
                subtitle: tr("Posts an update in Flux and optionally forwards it to Flux Remote")
                    .to_string(),
                source: "Flux Remote".to_string(),
                icon: IconName::Phone,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::NotifyOp,
            },
            CatalogItem {
                id: "core:project-check".into(),
                title: tr("Project check").to_string(),
                subtitle: tr("Runs tests or build check command to verify zero new errors")
                    .to_string(),
                source: "Flux".to_string(),
                icon: IconName::Terminal,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::ProjectCheckOp,
            },
            CatalogItem {
                id: "core:git-worktree".into(),
                title: tr("Git worktree").to_string(),
                subtitle: tr("Isolates background code tasks without switching your branch")
                    .to_string(),
                source: "Flux".to_string(),
                icon: IconName::Branch,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::GitWorktreeOp,
            },
            CatalogItem {
                id: "core:route-project-group".into(),
                title: tr("Project routing").to_string(),
                subtitle: tr("Selects the target repository from a project group by event rules")
                    .to_string(),
                source: "Flux".to_string(),
                icon: IconName::Folder,
                color: ui.violet,
                is_trigger: false,
                template: CatalogTemplate::RouteProjectGroupOp,
            },
        ],
    ));

    groups
}
