use gpui::{Hsla, SharedString};

use crate::base::theme::UiColors;
use crate::frame::ui::settings_view::AgentState;
use crate::i18n::tr;

impl AgentState {
    /// In a word or two, beside its dot.
    pub(in crate::frame::ui::settings_view) fn label(&self) -> SharedString {
        match self {
            Self::Checking => tr("Checking…"),
            Self::Missing => tr("Not installed"),
            Self::NeedsGit => tr("Needs Git for Windows"),
            Self::SignedOut => tr("Sign in required"),
            Self::Down(_) => tr("Doesn't respond"),
            Self::Blocked => tr("Stopped by the country check"),
            Self::Offline => tr("No connection"),
            Self::Spent(_) => tr("Limit used up"),
            Self::Ready => tr("Agent connected"),
        }
        .to_string()
        .into()
    }

    pub(in crate::frame::ui::settings_view) fn color(&self, ui: UiColors) -> Hsla {
        match self {
            Self::Ready => ui.success,
            Self::Checking => ui.text_muted,
            Self::Down(_) | Self::Blocked | Self::Spent(_) => ui.error,
            Self::Missing | Self::NeedsGit | Self::SignedOut | Self::Offline => ui.warning,
        }
    }
}
