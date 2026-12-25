//! A file's status as a letter, and how many lines changed.

use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, Stateful, div, px};

use crate::ui::rows::SMALL;
use flux_base::components as ui;
use flux_base::dialog::DialogFile;
use flux_base::i18n::tr;
use flux_base::theme::{self, UiColors};

/// The letter of a status, its color and what it means.
fn letter(status: FileStatus, ui: UiColors) -> (&'static str, Hsla, &'static str) {
    match status {
        FileStatus::Modified | FileStatus::TypeChanged => ("M", ui.warning, tr("Modified")),
        FileStatus::Added => ("A", ui.success, tr("Added")),
        FileStatus::Deleted => ("D", ui.error, tr("Deleted")),
        FileStatus::Renamed => ("R", ui.accent_text, tr("Renamed")),
        FileStatus::Untracked => ("?", ui.text_muted, tr("Not tracked")),
        FileStatus::Conflicted => ("!", ui.error, tr("Conflict")),
    }
}

/// The letter at the end of a file's row; its tooltip says the word.
pub(crate) fn status_mark(status: FileStatus, ui: UiColors) -> Stateful<Div> {
    let (letter, color, word) = letter(status, ui);
    div()
        .id("status")
        .flex_none()
        .w(px(12.))
        .text_center()
        .font_family(theme::code_font())
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .tooltip(ui::tooltip(word, None))
        .child(letter)
}

/// The file in the list of a question ([`Dialog::files`]).
///
/// [`Dialog::files`]: flux_base::dialog::Dialog::files
pub(crate) fn dialog_file(path: &str, status: FileStatus, ui: UiColors) -> DialogFile {
    let (letter, color, _) = letter(status, ui);
    DialogFile {
        path: path.to_string().into(),
        mark: Some((letter.into(), color)),
    }
}

/// "+3 −1"; a zero isn't said.
pub(crate) fn stats((added, removed): (usize, usize), ui: UiColors) -> Div {
    div()
        .flex_none()
        .flex()
        .gap(px(5.))
        .text_size(px(SMALL))
        .when(added > 0, |stats| {
            stats.child(div().text_color(ui.success).child(format!("+{added}")))
        })
        .when(removed > 0, |stats| {
            stats.child(div().text_color(ui.error).child(format!("−{removed}")))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_base::api::Appearance;
    use flux_base::theme::Theme;

    #[test]
    fn every_status_has_a_letter_of_its_own() {
        let ui = Theme::native(Appearance::Dark).ui;
        let letters: Vec<&str> = [
            FileStatus::Modified,
            FileStatus::Added,
            FileStatus::Deleted,
            FileStatus::Renamed,
            FileStatus::Untracked,
            FileStatus::Conflicted,
        ]
        .map(|status| letter(status, ui).0)
        .to_vec();
        assert_eq!(letters, ["M", "A", "D", "R", "?", "!"]);
    }
}
