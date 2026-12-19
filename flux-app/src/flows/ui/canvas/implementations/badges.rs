use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, Hsla, IntoElement, SharedString, div, px};

use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::flows::service::LiveNodeState;
use crate::flows::ui::canvas::mix_opaque;
use crate::flows::ui::editor::NodeTraceBadge;
use crate::i18n::trf;

pub(in crate::flows::ui::canvas) fn node_chip(
    glyph: Option<IconName>,
    text: impl Into<SharedString>,
    tone: Option<Hsla>,
    z: f32,
    ui: UiColors,
) -> AnyElement {
    let font_px = 10.5 * z;
    let icon_px = 11.0 * z;
    let (bg, border, fg) = match tone {
        Some(col) => (UiColors::tint(col, 0.13), UiColors::tint(col, 0.34), col),
        None => (ui.hover, ui.divider, ui.text_muted),
    };
    div()
        .max_w_full()
        .min_w_0()
        .overflow_hidden()
        .px(px(6.0 * z))
        .py(px(2.0 * z))
        .rounded(px((5.0 * z).clamp(3.0, 8.0)))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .gap(px(4.0 * z))
        .text_size(px(font_px))
        .text_color(fg)
        .children(glyph.map(|g| icon(g, fg).size(px(icon_px)).flex_none()))
        .child(div().min_w_0().truncate().child(text.into()))
        .into_any_element()
}

pub(in crate::flows::ui::canvas) fn render_trace_pill(
    badge: &NodeTraceBadge,
    z: f32,
    ui: UiColors,
) -> Div {
    let (bg, border, fg) = match badge.state {
        LiveNodeState::Running => (ui.accent, ui.accent, ui.on_accent),
        LiveNodeState::Done { .. } => (
            mix_opaque(ui.elevated, ui.success, 0.22),
            UiColors::tint(ui.success, 0.60),
            ui.success,
        ),
        LiveNodeState::WaitingApproval | LiveNodeState::Paused => (
            mix_opaque(ui.elevated, ui.warning, 0.22),
            UiColors::tint(ui.warning, 0.70),
            ui.warning,
        ),
        LiveNodeState::Rejected | LiveNodeState::Failed => (
            mix_opaque(ui.elevated, ui.error, 0.22),
            UiColors::tint(ui.error, 0.70),
            ui.error,
        ),
    };
    let h = (20.0 * z).clamp(13.0, 26.0);
    let font_px = (10.0 * z).clamp(6.5, 13.5);
    div()
        .absolute()
        .top(px(-h * 0.55))
        .right(px(10.0 * z))
        .h(px(h))
        .px(px((7.0 * z).clamp(4.0, 10.0)))
        .rounded(px(h * 0.5))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .text_size(px(font_px))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .whitespace_nowrap()
        .child(badge.label.clone())
}

pub(in crate::flows::ui::canvas) fn format_timer_chip_label(
    trigger_id: &str,
    settings: &serde_json::Value,
) -> String {
    if trigger_id == flux_flow::TIMER_CRON_TRIGGER {
        let expr = settings
            .get("cron")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("0 9 * * 1-5");
        return expr.to_string();
    }
    let mins = settings
        .get("interval_mins")
        .and_then(serde_json::Value::as_u64)
        .filter(|&m| m > 0)
        .unwrap_or(60);
    if mins.is_multiple_of(60) {
        trf("Every {0} h", &[&(mins / 60).to_string()])
    } else {
        trf("Every {0} min", &[&mins.to_string()])
    }
}
