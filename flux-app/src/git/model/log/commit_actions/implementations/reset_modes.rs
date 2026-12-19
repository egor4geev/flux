//! The modes of a reset, their labels and notes.

use flux_git::ResetMode;

use crate::i18n::tr;

pub(in crate::git) const RESET_MODES: [ResetMode; 4] = [
    ResetMode::Soft,
    ResetMode::Mixed,
    ResetMode::Hard,
    ResetMode::Keep,
];

pub(in crate::git) fn mode_label(mode: ResetMode) -> &'static str {
    match mode {
        ResetMode::Soft => tr("Soft"),
        ResetMode::Mixed => tr("Mixed"),
        ResetMode::Hard => tr("Hard"),
        ResetMode::Keep => tr("Keep"),
    }
}

pub(in crate::git) fn mode_note(mode: ResetMode) -> &'static str {
    match mode {
        ResetMode::Soft => {
            tr("Files aren't touched; the changes of the dropped commits stay staged.")
        }
        ResetMode::Mixed => {
            tr("Files aren't touched; the changes of the dropped commits stay, unstaged.")
        }
        ResetMode::Hard => tr(
            "Files become as in the commit: local changes and the dropped commits' changes are lost.",
        ),
        ResetMode::Keep => tr(
            "Files change as in the commit; local changes are kept, or the reset refuses if they are in the way.",
        ),
    }
}
