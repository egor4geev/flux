use flux_flow::{
    AgentCandidate, AgentStepSession, Flow, FlowId, Node, NodeId, NodeKind, QuotaRouterConfig,
};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, MouseButton, SharedString, div, px};

use crate::ui::canvas::{AgentLiveStripInfo, canvas_bg};
use crate::ui::editor::{FlowsView, ResolvedTrace, format_duration_ms};
use flux_agents::{self as agents, LimitLevel};
use flux_base::agent_registry;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::region_guard::{self, Verdict};
use flux_base::theme::UiColors;

impl FlowsView {
    pub(super) fn node_has_extra_banner(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        cx: &App,
    ) -> bool {
        match &node.kind {
            NodeKind::QuotaRouter(cfg) => self.quota_region_banner(cfg, cx).is_some(),
            NodeKind::Agent(_) => self.agent_node_live_info(flow, node, trace, cx).is_some(),
            _ => false,
        }
    }

    pub(super) fn render_node_extra_widget(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        z: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match &node.kind {
            NodeKind::QuotaRouter(cfg) => Some(self.render_quota_node_widget(cfg, z, ui, cx)),
            NodeKind::Agent(_) => self
                .agent_node_live_info(flow, node, trace, cx)
                .map(|info| self.render_agent_live_strip(&flow.id, info, z, ui, cx)),
            _ => None,
        }
    }

    /// The agents the router chooses from: how much of the 5-hour limit each has spent, and where
    /// the flows stop.
    fn render_quota_node_widget(
        &self,
        cfg: &QuotaRouterConfig,
        zoom: f32,
        ui: UiColors,
        cx: &App,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(6. * zoom))
            .mb(px(8. * zoom))
            .child(
                div()
                    .p(px(8. * zoom))
                    .rounded(px(8. * zoom))
                    .bg(canvas_bg(ui))
                    .flex()
                    .flex_col()
                    .gap(px(5. * zoom))
                    .children(
                        cfg.agents
                            .iter()
                            .map(|candidate| quota_row(candidate, zoom, ui, cx)),
                    ),
            )
            .children(self.quota_region_banner(cfg, cx).map(|(is_err, text)| {
                let tone = if is_err { ui.error } else { ui.amber };
                div()
                    .px(px(8. * zoom))
                    .py(px(5. * zoom))
                    .rounded(px(8. * zoom))
                    .bg(UiColors::tint(tone, 0.12))
                    .flex()
                    .items_center()
                    .gap(px(5. * zoom))
                    .text_size(px(11. * zoom))
                    .line_height(px(15. * zoom))
                    .text_color(tone)
                    .child(icon(IconName::Globe, tone).size(px(12. * zoom)).flex_none())
                    .child(div().flex_1().min_w_0().child(text))
            }))
            .into_any_element()
    }

    /// Evaluates live `RegionGuard` verdicts across candidate agents of a `QuotaRouter` node.
    fn quota_region_banner(&self, cfg: &QuotaRouterConfig, cx: &App) -> Option<(bool, String)> {
        if cfg.agents.is_empty() {
            return None;
        }
        let mut blocked_agents: Vec<(String, Option<String>)> = Vec::new();
        let mut allowed_any = false;
        let mut checking_any = false;

        for cand in &cfg.agents {
            let enabled = flux_base::settings::agent_config(&cand.agent_id, cx).enabled;
            if !enabled {
                continue;
            }
            match region_guard::verdict_for(&cand.agent_id, cx) {
                Verdict::Off | Verdict::Allowed(_) => allowed_any = true,
                Verdict::Checking => checking_any = true,
                Verdict::Blocked(check) => {
                    blocked_agents.push((cand.agent_id.clone(), Some(check.location.country)));
                }
                Verdict::Unknown(_) => {
                    blocked_agents.push((cand.agent_id.clone(), None));
                }
            }
        }

        if blocked_agents.is_empty() {
            return None;
        }
        let country = blocked_agents.iter().find_map(|(_, c)| c.clone());
        if !allowed_any && !checking_any {
            let msg = match country {
                Some(code) => trf("Country {0}: paused until route returns", &[&code]),
                None => tr("Blocked by country check").to_string(),
            };
            Some((true, msg))
        } else {
            let first = blocked_agents
                .first()
                .map(|(id, _)| flux_base::agent_registry::display_name(id, cx))
                .unwrap_or_default();
            let msg = match country {
                Some(code) => trf("{0} paused ({1}) · failover ready", &[&first, &code]),
                None => trf("{0} paused by country check", &[&first]),
            };
            Some((false, msg))
        }
    }

    fn agent_node_live_info(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        cx: &App,
    ) -> Option<AgentLiveStripInfo> {
        let model = self.model(cx)?;
        let m = model.read(cx);
        if let Some(active) = m.active_node_activity(&flow.id, &node.id, cx) {
            return Some(AgentLiveStripInfo {
                label: active.label,
                working: active.working,
                chat_target: active.session_id.map(|session_id| AgentStepSession {
                    node_id: node.id.clone(),
                    agent_id: active.agent_id,
                    session_id,
                    cwd: None,
                }),
            });
        }
        // Surface the matching real run's session only if that run actually visited this node
        // (never fall back to an unrelated older run during a Dry Run or for off-path nodes).
        let run_entry = if let Some(t) = trace {
            if t.is_dry_run {
                None
            } else {
                t.run_id.as_ref().and_then(|rid| {
                    m.recent_runs()
                        .iter()
                        .find(|r| &r.run_id == rid && r.path.contains(&node.id))
                })
            }
        } else {
            m.recent_runs().iter().rev().find(|r| {
                r.flow_id == flow.id && r.session_id.is_some() && r.path.contains(&node.id)
            })
        };
        let is_agent = |id: &NodeId| {
            flow.nodes
                .iter()
                .any(|n| &n.id == id && matches!(n.kind, NodeKind::Agent(_)))
        };
        if let Some(entry) = run_entry
            && let Some(step) = entry
                .agent_steps_or_legacy(is_agent)
                .into_iter()
                .find(|step| step.node_id == node.id)
        {
            let dur_ms = entry
                .step_durations_ms
                .iter()
                .find(|(nid, _)| nid == &node.id)
                .map(|(_, ms)| *ms)
                .unwrap_or(0);
            let label = if dur_ms > 0 {
                trf("Done · {0}", &[&format_duration_ms(dur_ms)])
            } else {
                tr("Completed").to_string()
            };
            return Some(AgentLiveStripInfo {
                label,
                working: false,
                chat_target: Some(step),
            });
        }
        None
    }

    /// What the agent of the block does, or how long it took; its chat is a click away.
    fn render_agent_live_strip(
        &self,
        flow_id: &FlowId,
        info: AgentLiveStripInfo,
        zoom: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chat = info.chat_target.map(|step| {
            let flow_id = flow_id.clone();
            div()
                .id(SharedString::from(format!(
                    "node-open-chat-{}",
                    step.session_id
                )))
                .flex_none()
                .px(px(4. * zoom))
                .rounded(px(4. * zoom))
                .text_color(ui.accent_text)
                .cursor_pointer()
                .hover(move |style| style.bg(UiColors::tint(ui.accent, 0.20)))
                .child(tr("Chat ↗"))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_step_chat(&flow_id, step.clone(), window, cx);
                }))
        });
        div()
            .mb(px(8. * zoom))
            .h(px(28. * zoom))
            .px(px(8. * zoom))
            .rounded(px(8. * zoom))
            .bg(UiColors::tint(ui.accent, 0.12))
            .flex()
            .items_center()
            .gap(px(6. * zoom))
            .text_size(px(11. * zoom))
            .child(
                div()
                    .flex_none()
                    .size(px(6. * zoom))
                    .rounded_full()
                    .bg(if info.working { ui.accent } else { ui.success }),
            )
            .child(div().flex_1().min_w_0().truncate().child(info.label))
            .children(chat)
            .into_any_element()
    }
}

/// An agent of the router: its name, the spent share with the mark where the flows stop, numbers.
fn quota_row(candidate: &AgentCandidate, zoom: f32, ui: UiColors, cx: &App) -> Div {
    let id = &candidate.agent_id;
    let spent = agents::limits_for(id, cx)
        .and_then(|limits| limits.five_hour.as_ref())
        .map(|window| window.utilization);
    let percent = spent.map(agents::percent);
    let cap = 100u8.saturating_sub(candidate.reserve_5h_pct);
    let blocked = matches!(
        region_guard::verdict_for(id, cx),
        Verdict::Blocked(_) | Verdict::Unknown(_)
    );
    let color = match spent.map(agents::limit_level) {
        _ if blocked => ui.error,
        Some(LimitLevel::Critical) => ui.error,
        Some(LimitLevel::Warning) => ui.amber,
        _ => ui.accent,
    };
    let numbers = match percent {
        _ if blocked => tr("Paused").to_string(),
        Some(percent) => format!("{percent} / {cap} %"),
        None => format!("— / {cap} %"),
    };
    let share = percent.map_or(0., |percent| (percent as f32 / 100.).clamp(0., 1.));
    let bar = div()
        .relative()
        .flex_1()
        .h(px(4. * zoom))
        .rounded(px(2. * zoom))
        .bg(ui.pressed)
        .child(
            div()
                .h_full()
                .w(gpui::relative(share))
                .rounded(px(2. * zoom))
                .bg(color),
        )
        .child(
            div()
                .absolute()
                .top(px(-2. * zoom))
                .bottom(px(-2. * zoom))
                .left(gpui::relative((cap as f32 / 100.).clamp(0.05, 0.98)))
                .w(px((2. * zoom).max(1.)))
                .bg(ui.amber),
        );
    div()
        .flex()
        .items_center()
        .gap(px(7. * zoom))
        .text_size(px(11. * zoom))
        .child(
            div()
                .flex_none()
                .w(px(50. * zoom))
                .truncate()
                .child(agent_registry::display_name(id, cx)),
        )
        .child(bar)
        .child(
            div()
                .flex_none()
                .text_color(if blocked { ui.error } else { ui.text_muted })
                .child(numbers),
        )
}
