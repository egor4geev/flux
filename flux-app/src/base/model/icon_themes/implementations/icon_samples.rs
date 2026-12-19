//! The sample files a set is shown with on the settings page.

use crate::base::icons::{self, FileIcon};
use crate::base::model::icon_themes::{STATE, folder_with, resolve_with};
use crate::base::theme::UiColors;

/// The files a set's preview shows (Settings → Appearance → File Icons, Quick Switch).
pub const SAMPLE_FILES: [&str; 6] = [
    "main.rs",
    "App.tsx",
    "package.json",
    "README.md",
    "Dockerfile",
    ".gitignore",
];

/// How the set `name` draws a few files and a folder ([`SAMPLE_FILES`], then a closed folder),
/// without putting it in use; `None` (or a set that isn't there) — Flux's plain icons.
pub fn sample_icons(name: Option<&str>, ui: &UiColors) -> Vec<FileIcon> {
    let state = STATE.read().unwrap();
    let theme = name.and_then(|name| {
        state
            .themes
            .iter()
            .rev()
            .find(|theme| theme.name.as_ref() == name)
            .cloned()
    });
    let theme = theme.as_deref();
    let mut samples: Vec<FileIcon> = SAMPLE_FILES
        .iter()
        .map(|file| {
            resolve_with(theme, &state.languages, &file.to_ascii_lowercase(), ui)
                .unwrap_or_else(|| icons::builtin_file_icon(file, ui))
        })
        .collect();
    samples.push(
        folder_with(theme, false, ui).unwrap_or_else(|| icons::builtin_folder_icon(false, ui)),
    );
    samples
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::base::icons::{IconName, IconSource};
    use crate::base::theme::Theme;

    #[test]
    fn plain_icons_without_a_set() {
        let ui = Theme::flux_night().ui;
        let samples = sample_icons(Some("No Such Set"), &ui);
        assert_eq!(samples.len(), SAMPLE_FILES.len() + 1);
        assert!(
            samples[..SAMPLE_FILES.len()]
                .iter()
                .all(|icon| icon.source == IconSource::Builtin(IconName::File))
        );
        assert_eq!(
            samples.last().unwrap().source,
            IconSource::Builtin(IconName::Folder)
        );
    }
}
