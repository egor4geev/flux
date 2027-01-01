use flux_run::RunLanguage;
use gpui::Hsla;

use crate::base::icons::IconName;
use crate::base::theme::UiColors;

/// Maps a [`RunLanguage`] to a monochrome icon and its semantic color token from [`UiColors`].
pub(in crate::run::ui::toolbar) fn language_icon(
    language: RunLanguage,
    ui: UiColors,
) -> (IconName, Hsla) {
    match language {
        RunLanguage::Rust => (IconName::Bolt, ui.orange),
        RunLanguage::JavaScript => (IconName::Sparkle, ui.amber),
        RunLanguage::Python => (IconName::Terminal, ui.blue),
        RunLanguage::Go => (IconName::Forward, ui.cyan),
        RunLanguage::Cpp => (IconName::Gauge, ui.indigo),
        RunLanguage::Make => (IconName::Checklist, ui.teal),
        RunLanguage::Shell => (IconName::Terminal, ui.green),
        RunLanguage::Generic => (IconName::Play, ui.text_muted),
    }
}
