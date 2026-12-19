//! A conflicted file opened from the commit window: the merge tool or the Conflicts dialog.

use flux_git::ConflictKind;
use gpui::{Action, App, Window};

use crate::git::{self, Change};

/// A conflicted file: the merge tool when both sides have a text, otherwise the Conflicts dialog
/// (a file one side deleted is resolved by taking a side).
pub(in crate::git::ui::commit::panel) fn open_conflict(
    change: &Change,
    window: &mut Window,
    cx: &mut App,
) {
    let action: Box<dyn Action> = if change.conflict.is_none_or(ConflictKind::mergeable) {
        Box::new(git::OpenMerge {
            repo: change.repo,
            path: change.path.clone(),
        })
    } else {
        Box::new(git::ResolveConflicts)
    };
    window.dispatch_action(action, cx);
}
