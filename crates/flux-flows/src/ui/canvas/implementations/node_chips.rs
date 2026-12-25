use flux_flow::{
    AgentNodeConfig, AgentSelection, ApprovalMode, Flow, FlowScope, FluxOpConfig, GuardConfig,
    Node, NodeId, NodeKind, PausePolicy, SandboxProfile, TriggerConfig,
};
use gpui::prelude::*;
use gpui::{App, Div, Hsla, div, px};

use crate::model::flow_list::timer_label;
use crate::ui::canvas::NodeChip;
use crate::ui::editor::{FlowsView, trigger_label};
use crate::ui::targets;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::theme::UiColors;

impl FlowsView {
    /// What the block's settings come to, in a few words each.
    pub(super) fn render_node_chips(
        &self,
        flow: &Flow,
        node: &Node,
        zoom: f32,
        ui: UiColors,
        cx: &App,
    ) -> Option<Div> {
        let mut chips = Vec::new();
        // The bound chats (plugin API 0.9): nothing for «all».
        let targets = self.targets_by_plugin(flow, cx);
        if let Some((text, private)) = targets::node_target_chip(flow, &node.kind, &targets, cx) {
            chips.push(if private {
                NodeChip::new(text).glyph(IconName::Hidden).tone(ui.violet)
            } else {
                NodeChip::new(text).glyph(IconName::Chat)
            });
        }
        chips.extend(match &node.kind {
            NodeKind::Trigger(cfg) => trigger_chips(cfg, ui),
            NodeKind::Guard(cfg) => guard_chips(cfg, ui),
            NodeKind::QuotaRouter(cfg) if cfg.keep_awake => {
                vec![
                    NodeChip::new(tr("Keep awake"))
                        .glyph(IconName::Bolt)
                        .tone(ui.success),
                ]
            }
            NodeKind::QuotaRouter(_) => Vec::new(),
            NodeKind::Agent(cfg) => agent_chips(flow, &node.id, cfg, ui, cx),
            NodeKind::Approval(cfg) => {
                vec![
                    approval_chip(&cfg.mode, flow, ui),
                    NodeChip::new("Flux Remote").glyph(IconName::Phone),
                ]
            }
            NodeKind::PluginAction(cfg) if cfg.write => {
                vec![approval_chip(&cfg.approval, flow, ui)]
            }
            NodeKind::PluginAction(_) => vec![NodeChip::new(tr("Autonomous")).tone(ui.success)],
            NodeKind::FluxOp(op) => flux_op_chips(op),
        });
        (!chips.is_empty()).then(|| {
            div()
                .when(node.description.is_empty(), |row| row.mt(px(8. * zoom)))
                .flex()
                .flex_wrap()
                .gap(px(4. * zoom))
                .children(chips.into_iter().map(|chip| chip.render(zoom, ui)))
        })
    }
}

fn trigger_chips(cfg: &TriggerConfig, ui: UiColors) -> Vec<NodeChip> {
    let pause = NodeChip::new(match cfg.pause_policy {
        PausePolicy::QueueAndRun => tr("Queue on pause"),
        PausePolicy::WaitUntilStaleThenDigest { .. } => tr("30m → digest"),
        PausePolicy::DropWhilePaused => tr("Skip on pause"),
    });
    if cfg.plugin_id == flux_flow::TIMER_PLUGIN_ID {
        let schedule = timer_label(&cfg.trigger_id, &cfg.settings);
        return vec![
            NodeChip::new(schedule)
                .glyph(IconName::Clock)
                .tone(ui.violet),
            pause,
        ];
    }
    let mut chips = vec![NodeChip::new(trigger_label(&cfg.trigger_id))];
    if cfg.filter_self {
        chips.push(NodeChip::new(tr("Ignore own")));
    }
    chips.push(pause);
    chips
}

fn guard_chips(cfg: &GuardConfig, ui: UiColors) -> Vec<NodeChip> {
    let mut chips = Vec::new();
    if cfg.cooldown_secs > 0 {
        let pause = trf("Cooldown {0}s", &[&cfg.cooldown_secs.to_string()]);
        chips.push(NodeChip::new(pause));
    }
    if cfg.max_streak > 0 {
        let streak = trf("≤ {0} in a row", &[&cfg.max_streak.to_string()]);
        chips.push(NodeChip::new(streak));
    }
    if let Some(quiet) = cfg.quiet_hours {
        let hours = format!(
            "{:02}:{:02}–{:02}:{:02}",
            quiet.start_hour, quiet.start_minute, quiet.end_hour, quiet.end_minute
        );
        chips.push(NodeChip::new(hours).glyph(IconName::Moon).tone(ui.violet));
    }
    if cfg.condition.is_some() {
        chips.push(
            NodeChip::new(tr("Condition"))
                .glyph(IconName::Filter)
                .tone(ui.amber),
        );
    }
    chips
}

fn agent_chips(
    flow: &Flow,
    id: &NodeId,
    cfg: &AgentNodeConfig,
    ui: UiColors,
    cx: &App,
) -> Vec<NodeChip> {
    let project = cfg
        .project_override
        .clone()
        .unwrap_or_else(|| match &flow.scope {
            FlowScope::Global => tr("Global").to_string(),
            FlowScope::Project { project_id, .. } => project_id.clone(),
            FlowScope::ProjectGroup { group_id } => group_id.clone(),
        });
    let mut chips = vec![
        NodeChip::new(project).glyph(IconName::Folder),
        match cfg.sandbox {
            SandboxProfile::ReadOnly => NodeChip::new(tr("Read-only")).tone(ui.success),
            SandboxProfile::Plan => NodeChip::new(tr("Plan")),
            SandboxProfile::WorktreeCode => NodeChip::new(tr("Worktree + code")).tone(ui.amber),
        },
    ];
    chips.extend(match &cfg.agent {
        // Pinned after a router: the router's choice doesn't reach it.
        AgentSelection::Specific { agent_id } if crate::models::router_upstream(flow, id) => {
            let name = flux_base::agent_registry::display_name(agent_id, cx);
            Some(NodeChip::new(trf("Always {0}", &[&name])).tone(ui.amber))
        }
        AgentSelection::FromRouter => cfg
            .model
            .as_deref()
            .and_then(crate::models::class_label)
            .map(NodeChip::new),
        AgentSelection::Specific { .. } => cfg.model.clone().map(NodeChip::new),
    });
    if cfg.sandbox == SandboxProfile::WorktreeCode && cfg.allow_git_push {
        chips.push(
            NodeChip::new("git push")
                .glyph(IconName::Branch)
                .tone(ui.amber),
        );
    }
    chips.push(NodeChip::new(trf(
        "≤ {0} turns",
        &[&cfg.max_turns.to_string()],
    )));
    if !cfg.branches.is_empty() {
        let router = NodeChip::new(tr("AI Router")).glyph(IconName::Bolt);
        chips.push(router.tone(ui.accent_text));
    }
    chips
}

fn approval_chip(mode: &ApprovalMode, flow: &Flow, ui: UiColors) -> NodeChip {
    if *mode == ApprovalMode::FullAutonomy && flow.is_full_autonomy_valid() {
        NodeChip::new(tr("Full autonomy")).tone(ui.success)
    } else {
        NodeChip::new(tr("With approval"))
            .glyph(IconName::Shield)
            .tone(ui.amber)
    }
}

fn flux_op_chips(op: &FluxOpConfig) -> Vec<NodeChip> {
    match op {
        FluxOpConfig::ProjectCheck { command, .. } => vec![NodeChip::new(command.clone())],
        FluxOpConfig::GitWorktree {
            branch_template, ..
        } => {
            vec![NodeChip::new(branch_template.clone())]
        }
        FluxOpConfig::Notify {
            title_template,
            also_remote,
            ..
        } => {
            let title = if title_template.trim().is_empty() {
                tr("Notification").to_string()
            } else {
                title_template.clone()
            };
            let mut chips = vec![NodeChip::new(title).glyph(IconName::Bell)];
            if *also_remote {
                chips.push(NodeChip::new("Flux Remote").glyph(IconName::Phone));
            }
            chips
        }
        FluxOpConfig::RouteProjectGroup => {
            vec![NodeChip::new(tr("Project routing")).glyph(IconName::Folder)]
        }
    }
}

/// A chip's own color, or the text's.
pub(super) fn chip_colors(tone: Option<Hsla>, ui: UiColors) -> (Hsla, Hsla) {
    match tone {
        Some(color) => (UiColors::tint(color, 0.12), color),
        None => (ui.hover, ui.text_soft),
    }
}
