use gpui::prelude::*;
use gpui::{Div, FontWeight, div, px};

use crate::service::LiveNodeState;
use crate::ui::canvas::mix_opaque;
use crate::ui::editor::NodeTraceBadge;
use flux_base::icons::{IconName, icon};
use flux_base::theme::UiColors;

/// How the block's step went, on the card's upper edge.
pub(in crate::ui::canvas) fn render_trace_pill(
    badge: &NodeTraceBadge,
    zoom: f32,
    ui: UiColors,
) -> Div {
    let (back, text, glyph) = match badge.state {
        LiveNodeState::Running => (ui.accent, ui.on_accent, None),
        LiveNodeState::Done { .. } => (
            mix_opaque(ui.elevated, ui.success, 0.18),
            ui.success,
            Some(IconName::Check),
        ),
        LiveNodeState::WaitingApproval | LiveNodeState::Paused => {
            (mix_opaque(ui.elevated, ui.amber, 0.18), ui.amber, None)
        }
        LiveNodeState::Rejected | LiveNodeState::Failed => {
            (mix_opaque(ui.elevated, ui.error, 0.18), ui.error, None)
        }
    };
    div()
        .absolute()
        .top(px(-11. * zoom))
        .right(px(10. * zoom))
        .h(px(21. * zoom))
        .px(px(8. * zoom))
        .flex()
        .items_center()
        .gap(px(4. * zoom))
        .rounded(px(10.5 * zoom))
        .border_1()
        .border_color(UiColors::tint(text, 0.35))
        .bg(back)
        .text_size(px(11. * zoom))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text)
        .whitespace_nowrap()
        .children(glyph.map(|glyph| icon(glyph, text).size(px(11. * zoom))))
        .child(badge.label.clone())
}
