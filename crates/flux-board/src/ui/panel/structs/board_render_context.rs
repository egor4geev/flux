use gpui::SharedString;

use flux_base::icons::IconName;
use flux_base::theme::UiColors;

/// Frame-level presentation inputs passed from the chat tab into board renderers.
#[derive(Clone, Debug)]
pub struct BoardRenderContext {
    /// Unique prefix per chat tab so interactive GPUI element IDs never collide across split tabs.
    pub scope: SharedString,
    pub agent_name: SharedString,
    pub agent_icon: IconName,
    pub chat_width: f32,
    pub chat_height: f32,
    pub dark: bool,
    pub ui: UiColors,
}
