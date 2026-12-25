use crate::ToolWindow;
use crate::ui::dialog::DialogFrame;

/// The size of a large window whose manifest doesn't say one.
const WIDTH: u32 = 820;

const HEIGHT: u32 = 560;

impl DialogFrame {
    /// The frame of a plugin's window shown over the app.
    pub fn of(tool: &ToolWindow) -> Self {
        let icon = tool.icon_path();
        if !tool.is_large() {
            return DialogFrame::Dialog { icon };
        }
        DialogFrame::Window {
            width: tool.width.unwrap_or(WIDTH) as f32,
            height: tool.height.unwrap_or(HEIGHT) as f32,
            icon,
        }
    }

    pub fn is_large(&self) -> bool {
        matches!(self, DialogFrame::Window { .. })
    }
}
