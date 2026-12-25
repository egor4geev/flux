//! A commit while a merge is in progress: what stops it.

use flux_git::FileStatus;

use crate::{Change, CheckState};
use flux_base::i18n::tr;

/// Why the checked changes can't be committed while a merge is in progress: its commit concludes
/// it, so it takes every change of its repository whole (`states` — the checkbox of each change),
/// and no file may be conflicted. `None` — they can.
pub(crate) fn merge_commit_problem(
    changes: &[Change],
    states: &[CheckState],
    merging: &[usize],
) -> Option<&'static str> {
    let in_merge = |change: &&Change| merging.contains(&change.repo);
    if changes
        .iter()
        .filter(in_merge)
        .any(|change| change.status == FileStatus::Conflicted)
    {
        return Some(tr("Resolve the conflicts first"));
    }
    let partly = changes.iter().zip(states).any(|(change, state)| {
        merging.contains(&change.repo)
            && change.status != FileStatus::Untracked
            && *state != CheckState::Checked
    });
    partly.then(|| tr("A merge is committed as a whole: check all its changes"))
}
