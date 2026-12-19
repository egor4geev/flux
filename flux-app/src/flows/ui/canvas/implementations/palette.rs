use flux_flow::{NodeKind, ZoneTone};
use gpui::{App, Hsla};

use crate::base::icons::IconName;
use crate::base::theme::UiColors;
use crate::flows::ui::editor::plugin_short_name;
use crate::flows::view::geometry::PortTone;
use crate::i18n::tr;

/// Mixes two [`Hsla`] colors in RGBA space and forces full opacity for opaque canvas surfaces.
pub(in crate::flows::ui) fn mix_opaque(a: Hsla, b: Hsla, t: f32) -> Hsla {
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

/// Canvas surface color derived strictly from `UiColors` tokens (deep on Night, soft cool on Day).
pub(in crate::flows::ui) fn canvas_bg(ui: UiColors) -> Hsla {
    mix_opaque(ui.island, ui.frame, 0.55)
}

/// Semantic accent color for each [`NodeKind`], derived solely from [`UiColors`].
pub(in crate::flows) fn node_accent_color(kind: &NodeKind, ui: UiColors) -> Hsla {
    match kind {
        NodeKind::Trigger(cfg) => {
            if cfg.plugin_id == "flux.yandex" {
                ui.amber
            } else if cfg.plugin_id == "flux.fluxgram" {
                ui.cyan
            } else {
                ui.info
            }
        }
        NodeKind::Guard(_) => ui.amber,
        NodeKind::QuotaRouter(_) => ui.orange,
        NodeKind::Agent(_) => ui.accent,
        NodeKind::Approval(_) => ui.warning,
        NodeKind::PluginAction(_) => ui.success,
        NodeKind::FluxOp(_) => ui.violet,
    }
}

pub(in crate::flows) fn node_icon_name(kind: &NodeKind) -> IconName {
    match kind {
        NodeKind::Trigger(cfg) => match cfg.plugin_id.as_str() {
            "flux.fluxgram" => IconName::Send,
            "flux.yandex" => {
                if cfg.trigger_id == "board-update" {
                    IconName::Board
                } else {
                    IconName::Bell
                }
            }
            "flux.timer" => IconName::Clock,
            _ => IconName::Bolt,
        },
        NodeKind::Guard(cfg) => {
            if cfg.quiet_hours.is_some() && cfg.cooldown_secs == 0 && cfg.max_streak == 0 {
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
        NodeKind::PluginAction(cfg) => match (cfg.plugin_id.as_str(), cfg.tool_name.as_str()) {
            ("flux.fluxgram", _) => IconName::Chat,
            ("flux.yandex", "transition_task") => IconName::ArrowRight,
            ("flux.yandex", _) => IconName::Chat,
            ("flux.remote", _) => IconName::Phone,
            _ => IconName::Plug,
        },
        NodeKind::FluxOp(op) => match op {
            flux_flow::FluxOpConfig::ProjectCheck { .. } => IconName::Terminal,
            flux_flow::FluxOpConfig::GitWorktree { .. } => IconName::Branch,
            flux_flow::FluxOpConfig::Notify { also_remote, .. } => {
                if *also_remote {
                    IconName::Phone
                } else {
                    IconName::Bell
                }
            }
            flux_flow::FluxOpConfig::RouteProjectGroup => IconName::Folder,
        },
    }
}

pub(in crate::flows::ui) fn node_category_label(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Trigger(_) => tr("Trigger"),
        NodeKind::Guard(_) => tr("Guard"),
        NodeKind::QuotaRouter(_) => tr("Quotas"),
        NodeKind::Agent(_) => tr("Agent"),
        NodeKind::Approval(_) => tr("Control"),
        NodeKind::PluginAction(_) => tr("Action"),
        NodeKind::FluxOp(_) => "Flux",
    }
}

pub(in crate::flows::ui) fn node_source_label(kind: &NodeKind, cx: &App) -> String {
    match kind {
        NodeKind::Trigger(cfg) => plugin_short_name(&cfg.plugin_id, cx),
        NodeKind::PluginAction(cfg) => plugin_short_name(&cfg.plugin_id, cx),
        NodeKind::Agent(_) => tr("Agents").to_string(),
        NodeKind::Guard(_) | NodeKind::QuotaRouter(_) | NodeKind::Approval(_) => {
            tr("Flux Core").to_string()
        }
        NodeKind::FluxOp(_) => "Flux".to_string(),
    }
}

pub(in crate::flows::ui::canvas) fn port_tone_color(tone: PortTone, ui: UiColors) -> Hsla {
    match tone {
        PortTone::TriggerTelegram => ui.cyan,
        PortTone::TriggerTracker => ui.amber,
        PortTone::Success => ui.success,
        PortTone::Accent => ui.accent,
        PortTone::Info => ui.info,
        PortTone::Error => ui.error,
        PortTone::Muted => ui.dim,
    }
}

pub(in crate::flows::ui) fn zone_tone_color(tone: ZoneTone, ui: UiColors) -> Hsla {
    match tone {
        ZoneTone::Input => ui.cyan,
        ZoneTone::Autonomous => ui.success,
        ZoneTone::Approval => ui.warning,
        ZoneTone::Neutral => ui.dim,
    }
}
