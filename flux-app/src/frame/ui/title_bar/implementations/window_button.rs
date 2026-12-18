use gpui::WindowControlArea;

use crate::base::icons::IconName;
use crate::frame::ui::title_bar::WindowButton;

impl WindowButton {
    /// What Windows does with a press on it.
    pub(in crate::frame::ui::title_bar) fn area(self) -> WindowControlArea {
        match self {
            Self::Minimize => WindowControlArea::Min,
            Self::Maximize | Self::Restore => WindowControlArea::Max,
            Self::Close => WindowControlArea::Close,
        }
    }

    pub(in crate::frame::ui::title_bar) fn icon(self) -> IconName {
        match self {
            Self::Minimize => IconName::WindowMinimize,
            Self::Maximize => IconName::WindowMaximize,
            Self::Restore => IconName::WindowRestore,
            Self::Close => IconName::WindowClose,
        }
    }

    pub(in crate::frame::ui::title_bar) fn id(self) -> &'static str {
        match self {
            Self::Minimize => "window-minimize",
            Self::Maximize => "window-maximize",
            Self::Restore => "window-restore",
            Self::Close => "window-close",
        }
    }
}
