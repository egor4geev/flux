//! The menu of version control operations (⌃V), as the VCS Operations popup of JetBrains IDEs, in
//! its order: Commit, Push, Update Project, Pull, Fetch; Branches, New Branch, Checkout Tag or
//! Revision; Stash, Unstash; what concludes or undoes an operation in progress (Resolve Conflicts,
//! Continue / Skip / Abort); Show Diff, Rollback, Show History (of the file, of the selection) and
//! Annotate of the active file; Show Changes, Refresh — what
//! doesn't apply right now is dimmed.

use std::path::Path;

use flux_git::RepoState;
use gpui::{App, Context, Entity, Window, actions};

use crate::base::context_menu::ContextMenu;
use crate::editor::blame;
use crate::git::commit_panel::confirm_rollback;
use crate::git::{self, GitEvent, GitStore};
use crate::i18n::tr;

// In the `git` namespace: the palette shows it as "Git: Rollback File".
actions!(git, [RollbackFile]);

/// Builds the VCS Operations context menu for the current repository state and active file.
pub fn build_menu(
    git: &Entity<GitStore>,
    active: Option<&Path>,
    annotated: bool,
    has_selection: bool,
    window: &mut Window,
    cx: &mut Context<ContextMenu>,
) -> ContextMenu {
    let (has_repo, has_changes, has_conflicts, states, file_changed, file_tracked, has_history) = {
        let git = git.read(cx);
        let has_repo = !git.repos().is_empty();
        let has_changes = !git.changes().is_empty();
        let has_conflicts = !git.conflicts().is_empty();
        let states: Vec<RepoState> = git
            .repos_in_progress()
            .into_iter()
            .map(|repo| git.operation(repo).state)
            .collect();
        let file_status = active.and_then(|path| git.status_of(path));
        let file_changed = file_status.is_some();
        let file_tracked =
            file_status.is_some_and(|status| status != flux_git::FileStatus::Untracked);
        // History and annotations: a file of a repository that isn't new.
        let in_repo = active.is_some_and(|path| git.repo_index(path).is_some());
        let has_history = in_repo
            && !matches!(
                file_status,
                Some(flux_git::FileStatus::Untracked | flux_git::FileStatus::Added)
            );
        (
            has_repo,
            has_changes,
            has_conflicts,
            states,
            file_changed,
            file_tracked,
            has_history,
        )
    };
    let mut menu = ContextMenu::new(window, cx)
        .title(tr("Git"))
        .entry_if(has_repo, tr("Commit…"), git::Commit)
        .entry_if(has_repo, tr("Push…"), git::Push)
        .entry_if(has_repo, tr("Update Project…"), git::UpdateProject)
        .entry_if(has_repo, tr("Pull…"), git::Pull)
        .entry_if(has_repo, tr("Fetch"), git::Fetch)
        .separator()
        .entry_if(has_repo, tr("Branches…"), git::Branches)
        .entry_if(has_repo, tr("New Branch…"), git::NewBranch)
        .entry_if(
            has_repo,
            tr("Checkout Tag or Revision…"),
            git::CheckoutRevision,
        )
        .separator()
        .entry_if(
            has_repo && has_changes,
            tr("Stash Changes…"),
            git::StashChanges,
        )
        .entry_if(has_repo, tr("Unstash Changes…"), git::UnstashChanges);
    if has_conflicts || !states.is_empty() {
        menu = operation_entries(menu, has_conflicts, &states);
    }
    menu = menu
        .separator()
        .entry_if(file_changed, tr("Show Diff"), git::ShowDiff)
        .entry_if(file_tracked, tr("Rollback…"), RollbackFile)
        .entry_if(has_history, tr("Show History"), git::ShowFileHistory)
        .entry_if(
            has_history && has_selection,
            tr("Show History for Selection"),
            git::ShowSelectionHistory,
        );
    menu = match annotated {
        true => menu.entry(tr("Close Annotations"), blame::CloseAnnotations),
        false => menu.entry_if(has_history, tr("Annotate with Git Blame"), git::Annotate),
    };
    menu.separator()
        .entry_if(
            has_repo && has_changes,
            tr("Show Changes"),
            git::ToggleCommitWindow,
        )
        .entry_if(has_repo, tr("Refresh"), git::Refresh)
}

/// Entries that resolve, conclude or undo an operation in progress.
fn operation_entries(menu: ContextMenu, has_conflicts: bool, states: &[RepoState]) -> ContextMenu {
    let menu = menu.separator().entry_if(
        has_conflicts,
        tr("Resolve Conflicts…"),
        git::ResolveConflicts,
    );
    if states.contains(&RepoState::Rebasing) {
        menu.entry_if(
            !has_conflicts,
            tr("Continue Rebase"),
            git::ContinueOperation,
        )
        .entry(tr("Skip Commit"), git::SkipCommit)
        .entry(tr("Abort Rebase"), git::AbortOperation)
    } else if states.contains(&RepoState::Merging) {
        menu.entry(tr("Abort Merge"), git::AbortOperation)
    } else if states.contains(&RepoState::CherryPicking) {
        menu.entry_if(
            !has_conflicts,
            tr("Continue Cherry-Pick"),
            git::ContinueOperation,
        )
        .entry(tr("Abort Cherry-Pick"), git::AbortOperation)
    } else if states.contains(&RepoState::Reverting) {
        menu.entry_if(
            !has_conflicts,
            tr("Continue Revert"),
            git::ContinueOperation,
        )
        .entry(tr("Abort Revert"), git::AbortOperation)
    } else {
        menu
    }
}

/// Rollback… for `path`: the same confirmation flow as in the commit window.
pub fn rollback_file(git: Entity<GitStore>, path: &Path, window: &mut Window, cx: &mut App) {
    let change = git
        .read(cx)
        .changes()
        .into_iter()
        .find(|change| change.path == path);
    let Some(change) = change else {
        let message = tr("The file has no changes");
        return git.update(cx, |git, cx| {
            git.report(GitEvent::Message(message.into()), cx)
        });
    };
    confirm_rollback(git, vec![change], window, cx, |_, _| {});
}
