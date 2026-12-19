use flux_agent::ModeRole;
use gpui::Hsla;

use crate::base::theme::UiColors;

pub(in crate::agents::ui::composer) fn mode_color(role: ModeRole, ui: &UiColors) -> Hsla {
    match role {
        ModeRole::Default | ModeRole::Custom => ui.text_muted,
        ModeRole::AcceptEdits => ui.success,
        ModeRole::Plan => ui.info,
        ModeRole::DontAsk | ModeRole::Auto => ui.warning,
        ModeRole::BypassPermissions => ui.error,
    }
}
