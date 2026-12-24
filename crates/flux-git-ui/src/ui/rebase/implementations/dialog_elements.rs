//! How a row's action looks.

use flux_git::RebaseAction;

use flux_base::i18n::tr;
use flux_base::theme::UiColors;

/// The label and color of an action in the list.
pub(in crate::ui::rebase) fn action_look(
    action: RebaseAction,
    ui: &UiColors,
) -> (&'static str, gpui::Hsla) {
    match action {
        RebaseAction::Pick => (tr("Pick"), ui.foreground),
        RebaseAction::Edit => (tr("Edit"), ui.blue),
        RebaseAction::Reword => (tr("Reword"), ui.violet),
        RebaseAction::Squash => (tr("Squash"), ui.amber),
        RebaseAction::Fixup => (tr("Fixup"), ui.orange),
        RebaseAction::Drop => (tr("Drop"), ui.error),
    }
}
