//! The badge of a row's action.

use flux_git::RebaseAction;

use crate::base::theme::UiColors;
use crate::i18n::tr;

/// The label and color of an action in the list.
pub(in crate::git::ui::rebase) fn action_badge(
    action: RebaseAction,
    ui: &UiColors,
) -> (&'static str, gpui::Hsla) {
    match action {
        RebaseAction::Pick => (tr("pick"), ui.text_muted),
        RebaseAction::Edit => (tr("edit"), ui.blue),
        RebaseAction::Reword => (tr("reword"), ui.violet),
        RebaseAction::Squash => (tr("squash"), ui.amber),
        RebaseAction::Fixup => (tr("fixup"), ui.orange),
        RebaseAction::Drop => (tr("drop"), ui.error),
    }
}
