//! A commit while a merge or a rebase is in progress: what stops it, the banner.

use flux_git::{ConflictKind, FileStatus, Operation, RepoState};
use gpui::{Action, App, Window};

use crate::git::ui::commit::panel::BannerAction;
use crate::git::{self, Change, CheckState};
use crate::i18n::{tr, trf};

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

/// The banner of an operation in progress: what is going on ("Rebasing main onto origin/main ·
/// 2/5") and what can be done. `current` — the current branch (or short hash); `name_of` names a
/// commit by a branch or tag pointing at it. `None` — nothing in progress.
pub(crate) fn banner_text(
    operation: &Operation,
    current: &str,
    name_of: impl Fn(&str) -> Option<String>,
) -> Option<(String, Vec<BannerAction>)> {
    let short = |oid: &str| oid.chars().take(7).collect::<String>();
    let commit = |oid: &Option<String>| -> String {
        oid.as_deref()
            .map(|oid| name_of(oid).unwrap_or_else(|| short(oid)))
            .unwrap_or_default()
    };
    use BannerAction::*;
    Some(match operation.state {
        RepoState::Merging => {
            let incoming = operation
                .incoming_name
                .clone()
                .unwrap_or_else(|| commit(&operation.incoming));
            (
                trf("Merging {0} into {1}", &[&incoming, &current]),
                vec![Abort],
            )
        }
        RepoState::Rebasing => {
            let branch = operation
                .rebase_branch
                .clone()
                .unwrap_or_else(|| tr("detached HEAD").to_string());
            let onto = commit(&operation.rebase_onto);
            let mut text = trf("Rebasing {0} onto {1}", &[&branch, &onto]);
            if let Some((step, total)) = operation.step {
                text.push_str(&format!(" · {step}/{total}"));
            }
            (text, vec![Continue, Skip, Abort])
        }
        RepoState::CherryPicking => (
            trf("Cherry-picking {0}", &[&commit(&operation.incoming)]),
            vec![Continue, Abort],
        ),
        RepoState::Reverting => (
            trf("Reverting {0}", &[&commit(&operation.incoming)]),
            vec![Continue, Abort],
        ),
        RepoState::Normal | RepoState::Bisecting => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banners_say_what_is_in_progress() {
        let name_of = |oid: &str| (oid == "beef00001111").then(|| "origin/main".to_string());
        let merging = Operation {
            state: RepoState::Merging,
            incoming: Some("abc1234567".into()),
            incoming_name: Some("feature/x".into()),
            ..Default::default()
        };
        assert_eq!(
            banner_text(&merging, "main", name_of),
            Some((
                "Merging feature/x into main".to_string(),
                vec![BannerAction::Abort]
            ))
        );
        let rebasing = Operation {
            state: RepoState::Rebasing,
            rebase_branch: Some("main".into()),
            rebase_onto: Some("beef00001111".into()),
            step: Some((2, 5)),
            ..Default::default()
        };
        assert_eq!(
            banner_text(&rebasing, "1a2b3c4", name_of),
            Some((
                "Rebasing main onto origin/main · 2/5".to_string(),
                vec![
                    BannerAction::Continue,
                    BannerAction::Skip,
                    BannerAction::Abort
                ]
            ))
        );
        let picking = Operation {
            state: RepoState::CherryPicking,
            incoming: Some("0123456789".into()),
            ..Default::default()
        };
        assert_eq!(
            banner_text(&picking, "main", name_of).map(|(text, _)| text),
            Some("Cherry-picking 0123456".to_string())
        );
        assert_eq!(banner_text(&Operation::default(), "main", name_of), None);
    }
}
