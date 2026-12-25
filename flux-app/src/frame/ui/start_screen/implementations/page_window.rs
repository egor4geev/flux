use crate::frame::ui::start_screen::PageWindow;
use crate::plugins::{ToggleToolWindow, ToolWindow};

impl PageWindow {
    /// The large ones among the plugins' `windows`, in their order.
    pub(crate) fn of(windows: &[ToolWindow]) -> Vec<Self> {
        windows
            .iter()
            .filter(|window| window.is_large())
            .map(|window| Self {
                title: window.title.clone(),
                icon: window.icon_path(),
                opens: ToggleToolWindow {
                    plugin: window.plugin.clone(),
                    window: window.id.clone(),
                },
            })
            .collect()
    }
}
