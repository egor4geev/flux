//! The operation in progress without a window: what it is, how its sides are called and what each
//! did to a file, which files the merge tool takes, the files from the dialog, the conflicts left.

use std::path::PathBuf;

use flux_git::{ConflictKind, RepoState};
use gpui::{App, Entity};

use crate::GitStore;
use crate::model::conflicts::FromDialog;
use flux_base::i18n::{tr, trf, trn};

/// What the operation in progress is, for the dialog and messages: "Merging feature/x into main",
/// "Rebasing main onto origin/main · 2/5"; an unstash that conflicted — "Unstash conflicts".
pub(crate) fn describe(git: &GitStore, repo: usize) -> String {
    let operation = git.operation(repo);
    let (ours, theirs) = git.conflict_sides(repo);
    match operation.state {
        RepoState::Merging => trf("Merging {0} into {1}", &[&theirs, &ours]),
        RepoState::Rebasing => {
            let branch = operation
                .rebase_branch
                .clone()
                .unwrap_or_else(|| tr("HEAD").to_string());
            let text = trf("Rebasing {0} onto {1}", &[&branch, &ours]);
            match operation.step {
                Some((step, total)) => format!("{text} · {step}/{total}"),
                None => text,
            }
        }
        RepoState::CherryPicking => trf("Cherry-picking {0}", &[&theirs]),
        RepoState::Reverting => trf("Reverting {0}", &[&theirs]),
        RepoState::Normal | RepoState::Bisecting => tr("Unstash conflicts").to_string(),
    }
}

/// The buttons that take a side whole, by what the sides are: ours and theirs.
pub(crate) fn accept_labels(state: RepoState) -> [&'static str; 2] {
    match state {
        RepoState::Rebasing => [tr("Accept Upstream"), tr("Accept Current")],
        RepoState::Normal | RepoState::Bisecting => [tr("Accept Yours"), tr("Accept Stash")],
        RepoState::Merging | RepoState::CherryPicking | RepoState::Reverting => {
            [tr("Accept Yours"), tr("Accept Theirs")]
        }
    }
}

/// What the operation needs once its conflicts are resolved.
pub(crate) fn next_step(state: RepoState) -> &'static str {
    match state {
        RepoState::Merging => tr("Commit to finish the merge."),
        RepoState::Rebasing | RepoState::CherryPicking | RepoState::Reverting => {
            tr("The operation can go on.")
        }
        RepoState::Normal | RepoState::Bisecting => {
            tr("The stash is kept: delete it when you no longer need it.")
        }
    }
}

/// What each side did to a conflicted file: ours and theirs. A file with one side and no base, and one gone on both
/// sides, come of a rename: git leaves the old name and the new ones apart.
pub(crate) fn side_changes(kind: Option<ConflictKind>) -> [&'static str; 2] {
    match kind {
        None | Some(ConflictKind::BothModified) => [tr("Modified"), tr("Modified")],
        Some(ConflictKind::BothAdded) => [tr("Added"), tr("Added")],
        Some(ConflictKind::AddedByUs) => [tr("Renamed"), tr("No file")],
        Some(ConflictKind::AddedByThem) => [tr("No file"), tr("Renamed")],
        Some(ConflictKind::DeletedByUs) => [tr("Deleted"), tr("Modified")],
        Some(ConflictKind::DeletedByThem) => [tr("Modified"), tr("Deleted")],
        Some(ConflictKind::BothDeleted) => [tr("Renamed"), tr("Renamed")],
    }
}

/// Whether the merge tool can take a file: both sides have a text.
pub(crate) fn mergeable(kind: Option<ConflictKind>, binary: bool) -> bool {
    whole_note(kind, binary).is_none()
}

/// Why a file is only taken whole; `None` — it can be merged.
pub(crate) fn whole_note(kind: Option<ConflictKind>, binary: bool) -> Option<&'static str> {
    match kind {
        None | Some(ConflictKind::BothModified | ConflictKind::BothAdded) => {
            binary.then(|| tr("The file is binary: take one side whole."))
        }
        Some(ConflictKind::DeletedByUs | ConflictKind::DeletedByThem) => {
            Some(tr("One side deleted the file: take either side whole."))
        }
        Some(ConflictKind::AddedByUs | ConflictKind::AddedByThem) => Some(tr(
            "Only one side has the file under this name: take that side to keep it.",
        )),
        Some(ConflictKind::BothDeleted) => Some(tr(
            "Both sides renamed the file: the old name goes with either.",
        )),
    }
}

/// "Resolved: palette.rs", "Resolved: 3 files".
pub(crate) fn resolved_note(paths: &[PathBuf]) -> String {
    let what = match paths {
        [path] => path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        paths => trn(paths.len(), "{n} file", "{n} files"),
    };
    trf("Resolved: {0}", &[&what])
}

/// Whether the dialog opened the merge tool of `path` (it should come back once the file is
/// resolved); the mark goes either way.
pub fn opened_from_dialog(path: &std::path::Path, cx: &mut App) -> bool {
    cx.try_global::<FromDialog>().is_some() && cx.global_mut::<FromDialog>().0.remove(path)
}

/// How many conflicts of a repository are left once `resolved` (relative paths) are.
pub(crate) fn remaining_after(
    git: &Entity<GitStore>,
    repo: usize,
    resolved: &[String],
    cx: &App,
) -> usize {
    git.read(cx)
        .conflicts()
        .iter()
        .filter(|change| change.repo == repo && !resolved.contains(&change.relative))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_are_named_by_what_they_are() {
        assert_eq!(
            accept_labels(RepoState::Merging),
            ["Accept Yours", "Accept Theirs"]
        );
        // In a rebase git's "ours" is the upstream, "theirs" the commit being replayed.
        assert_eq!(
            accept_labels(RepoState::Rebasing),
            ["Accept Upstream", "Accept Current"]
        );
        assert_eq!(
            accept_labels(RepoState::Normal),
            ["Accept Yours", "Accept Stash"]
        );
    }

    #[test]
    fn a_row_says_what_each_side_did() {
        let changes = |kind| side_changes(Some(kind));
        assert_eq!(side_changes(None), ["Modified", "Modified"]);
        assert_eq!(changes(ConflictKind::BothAdded), ["Added", "Added"]);
        assert_eq!(
            changes(ConflictKind::DeletedByThem),
            ["Modified", "Deleted"]
        );
        assert_eq!(changes(ConflictKind::DeletedByUs), ["Deleted", "Modified"]);
        assert_eq!(changes(ConflictKind::AddedByUs), ["Renamed", "No file"]);
        assert_eq!(changes(ConflictKind::BothDeleted), ["Renamed", "Renamed"]);
    }

    #[test]
    fn only_texts_both_sides_have_go_to_the_merge_tool() {
        for kind in [ConflictKind::BothModified, ConflictKind::BothAdded] {
            assert!(mergeable(Some(kind), false));
            assert!(!mergeable(Some(kind), true));
            assert!(whole_note(Some(kind), true).is_some_and(|note| note.contains("binary")));
        }
        assert!(mergeable(None, false));
        for kind in [
            ConflictKind::DeletedByUs,
            ConflictKind::DeletedByThem,
            ConflictKind::BothDeleted,
            ConflictKind::AddedByUs,
            ConflictKind::AddedByThem,
        ] {
            assert!(!mergeable(Some(kind), false), "{kind:?}");
        }
    }

    #[test]
    fn a_resolved_file_is_named_and_several_are_counted() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert_eq!(resolved_note(&paths(&["/a/src/b.rs"])), "Resolved: b.rs");
        assert_eq!(
            resolved_note(&paths(&["/a/b", "/a/c"])),
            "Resolved: 2 files"
        );
    }
}
