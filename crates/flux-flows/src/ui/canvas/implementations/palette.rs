use flux_flow::{AgentSelection, GuardConfig, NodeKind, ZoneTone};
use gpui::prelude::*;
use gpui::{App, Div, Hsla, div, px};

use crate::ui::editor::{ResolvedTrace, plugin_short_name};
use crate::view::geometry::PortTone;
use flux_base::agent_registry;
use flux_base::i18n::tr;
use flux_base::icons::{self, IconName, icon};
use flux_base::theme::UiColors;

/// Mixes two [`Hsla`] colors in RGBA space and forces full opacity for opaque canvas surfaces.
pub(in crate::ui) fn mix_opaque(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    let ra = a.to_rgb();
    let rb = b.to_rgb();
    let mut mixed = Hsla::from(gpui::Rgba {
        r: ra.r + (rb.r - ra.r) * t,
        g: ra.g + (rb.g - ra.g) * t,
        b: ra.b + (rb.b - ra.b) * t,
        a: 1.0,
    });
    mixed.a = 1.0;
    mixed
}

/// The canvas lies under the blocks as the editor does under the text.
pub(in crate::ui) fn canvas_bg(ui: UiColors) -> Hsla {
    ui.editor
}

/// A block's own background: the islands' color, opaque — the wires go under it.
pub(in crate::ui::canvas) fn card_bg(ui: UiColors) -> Hsla {
    mix_opaque(canvas_bg(ui), ui.island.alpha(1.), ui.island.a)
}

/// The color of a kind of blocks: of its tile here and in the list.
pub(crate) fn node_accent_color(kind: &NodeKind, ui: UiColors) -> Hsla {
    match kind {
        NodeKind::Trigger(cfg) if cfg.plugin_id == "flux.yandex" => ui.amber,
        NodeKind::Trigger(_) => ui.violet,
        NodeKind::Guard(cfg) if guards_only_quiet_hours(cfg) => ui.violet,
        NodeKind::Guard(_) | NodeKind::Approval(_) => ui.amber,
        NodeKind::QuotaRouter(_) => ui.orange,
        NodeKind::Agent(_) => ui.accent,
        NodeKind::PluginAction(_) => ui.success,
        NodeKind::FluxOp(_) => ui.text_soft,
    }
}

fn guards_only_quiet_hours(cfg: &GuardConfig) -> bool {
    cfg.quiet_hours.is_some() && cfg.cooldown_secs == 0 && cfg.max_streak == 0
}

pub(crate) fn node_icon_name(kind: &NodeKind) -> IconName {
    match kind {
        NodeKind::Trigger(cfg) => match cfg.plugin_id.as_str() {
            "flux.fluxgram" => IconName::Send,
            "flux.yandex" => IconName::Board,
            "flux.timer" => IconName::Clock,
            _ => IconName::Bolt,
        },
        NodeKind::Guard(cfg) => {
            if guards_only_quiet_hours(cfg) {
                IconName::Moon
            } else {
                IconName::Filter
            }
        }
        NodeKind::QuotaRouter(_) => IconName::Gauge,
        NodeKind::Agent(cfg) => {
            if !cfg.branches.is_empty() && cfg.max_turns <= 1 {
                IconName::Bolt
            } else {
                IconName::Agents
            }
        }
        NodeKind::Approval(_) => IconName::Shield,
        NodeKind::PluginAction(cfg) => match cfg.plugin_id.as_str() {
            "flux.fluxgram" => IconName::Send,
            "flux.yandex" => IconName::Board,
            "flux.remote" => IconName::Phone,
            _ => IconName::Plug,
        },
        NodeKind::FluxOp(op) => match op {
            flux_flow::FluxOpConfig::ProjectCheck { .. } => IconName::Terminal,
            flux_flow::FluxOpConfig::GitWorktree { .. } => IconName::Branch,
            flux_flow::FluxOpConfig::Notify { .. } => IconName::Phone,
            flux_flow::FluxOpConfig::RouteProjectGroup => IconName::Folder,
        },
    }
}

/// Whose block it is: a plugin's, an agent's or Flux' own.
fn node_source_label(kind: &NodeKind, cx: &App) -> String {
    match kind {
        NodeKind::Trigger(cfg) if cfg.plugin_id == flux_flow::TIMER_PLUGIN_ID => {
            tr("Schedule").to_string()
        }
        NodeKind::Trigger(cfg) => plugin_short_name(&cfg.plugin_id, cx),
        NodeKind::PluginAction(cfg) => plugin_short_name(&cfg.plugin_id, cx),
        NodeKind::Agent(cfg) => match &cfg.agent {
            AgentSelection::Specific { agent_id } => agent_registry::display_name(agent_id, cx),
            AgentSelection::FromRouter if !cfg.branches.is_empty() => tr("AI Router").to_string(),
            AgentSelection::FromRouter => tr("By the limits").to_string(),
        },
        NodeKind::Guard(_)
        | NodeKind::QuotaRouter(_)
        | NodeKind::Approval(_)
        | NodeKind::FluxOp(_) => tr("Flux Core").to_string(),
    }
}

/// The quiet line over a block's title: «Trigger · Schedule», «Agent · Claude», «Flux Core».
pub(in crate::ui) fn node_kind_line(
    kind: &NodeKind,
    trace: Option<&ResolvedTrace>,
    cx: &App,
) -> String {
    let chosen = trace.and_then(|trace| trace.selected_agent.as_deref());
    let source = match (kind, chosen) {
        (NodeKind::Agent(cfg), Some(agent)) if cfg.agent == AgentSelection::FromRouter => {
            agent_registry::display_name(agent, cx)
        }
        _ => node_source_label(kind, cx),
    };
    let sort = match kind {
        NodeKind::Trigger(_) => tr("Trigger"),
        NodeKind::Guard(_) => tr("Condition"),
        NodeKind::QuotaRouter(_) => tr("Limits"),
        NodeKind::Agent(_) => tr("Agent"),
        NodeKind::Approval(_) => tr("Control"),
        NodeKind::PluginAction(_) => tr("Action"),
        NodeKind::FluxOp(_) => return source,
    };
    format!("{sort} · {source}")
}

/// A block's icon on a tile of its kind's color; an agent's block has the agent's own mark, of
/// the one the router chose in `chosen` too. `sizes` are the tile, the icon and the radius.
pub(in crate::ui) fn node_tile(
    kind: &NodeKind,
    chosen: Option<&str>,
    (tile, glyph, radius): (f32, f32, f32),
    ui: UiColors,
    cx: &App,
) -> Div {
    let color = node_accent_color(kind, ui);
    let agent = match kind {
        NodeKind::Agent(cfg) if cfg.branches.is_empty() || cfg.max_turns > 1 => match &cfg.agent {
            AgentSelection::Specific { agent_id } => Some(agent_id.as_str()),
            AgentSelection::FromRouter => chosen,
        },
        _ => None,
    };
    let mark = agent.and_then(|agent| agent_registry::descriptor(agent, cx));
    div()
        .flex_none()
        .size(px(tile))
        .rounded(px(radius))
        .flex()
        .items_center()
        .justify_center()
        .bg(match kind {
            NodeKind::FluxOp(_) => ui.hover,
            _ => UiColors::tint(color, 0.16),
        })
        .child(match mark {
            Some(about) => icons::agent_brand_icon(&about, glyph, ui).into_any_element(),
            None => icon(node_icon_name(kind), color)
                .size(px(glyph))
                .into_any_element(),
        })
}

pub(in crate::ui::canvas) fn port_tone_color(tone: PortTone, ui: UiColors) -> Hsla {
    match tone {
        PortTone::TriggerTelegram | PortTone::TriggerTimer => ui.violet,
        PortTone::TriggerTracker => ui.amber,
        PortTone::Success => ui.success,
        PortTone::Accent => ui.accent,
        PortTone::Info => ui.info,
        PortTone::Error => ui.error,
        PortTone::Muted => ui.text_muted,
    }
}

pub(in crate::ui) fn zone_tone_color(tone: ZoneTone, ui: UiColors) -> Hsla {
    match tone {
        ZoneTone::Input => ui.cyan,
        ZoneTone::Autonomous => ui.success,
        ZoneTone::Approval => ui.amber,
        ZoneTone::Neutral => ui.text_muted,
    }
}
