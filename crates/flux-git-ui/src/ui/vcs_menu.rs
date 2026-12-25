//! The menu of version control operations (⌃V): Commit, Push, Update Project, Pull, Fetch; Branches, New Branch,
//! Checkout Tag or Revision, the log; Stash, Unstash; what concludes or undoes an operation in progress (Resolve
//! Conflicts, Continue / Skip / Abort); Show Diff, Rollback, Show History (of the file, of the selection) and Annotate of
//! the active file; Show Changes, Refresh. What doesn't apply right now is dimmed (`model::vcs_menu`).

use std::path::Path;

use flux_git::RepoState;
use gpui::{App, Context, Entity, Window, actions};

use crate::commit_panel::confirm_rollback;
use crate::model::vcs_menu::{Available, Facts};
use crate::{self as git, GitEvent, GitStore};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_editor::blame;

// In the `git` namespace: the palette shows it as "Git: Rollback File".
actions!(git, [RollbackFile]);

/// Builds the menu for the current repository state and active file.
pub fn build_menu(
    git: &Entity<GitStore>,
    active: Option<&Path>,
    annotated: bool,
    has_selection: bool,
    window: &mut Window,
    cx: &mut Context<ContextMenu>,
) -> ContextMenu {
    let (facts, branch) = {
        let git = git.read(cx);
        (
            facts(git, active, has_selection),
            current_branch(git, active),
        )
    };
    let on = Available::of(&facts);
    let title = match branch {
        Some(branch) => format!("{} · {branch}", tr("Git")),
        None => tr("Git").to_string(),
    };
    let mut menu = ContextMenu::new(window, cx)
        .title(title)
        .entry_if(on.repo, tr("Commit…"), git::Commit)
        .icon(IconName::Commit)
        .entry_if(on.branch, tr("Push…"), git::Push)
        .icon(IconName::Push)
        .entry_if(on.branch, tr("Update Project…"), git::UpdateProject)
        .icon(IconName::Update)
        .entry_if(on.branch, tr("Pull…"), git::Pull)
        .icon(IconName::Pull)
        .entry_if(on.repo, tr("Fetch"), git::Fetch)
        .icon(IconName::Refresh)
        .separator()
        .entry_if(on.repo, tr("Branches…"), git::Branches)
        .icon(IconName::Branch)
        .entry_if(on.repo, tr("New Branch…"), git::NewBranch)
        .icon(IconName::Plus)
        .entry_if(
            on.repo,
            tr("Checkout Tag or Revision…"),
            git::CheckoutRevision,
        )
        .icon(IconName::Tag)
        .entry_if(on.repo, tr("Git Log"), git::ToggleGitWindow)
        .icon(IconName::GitLog)
        .separator()
        .entry_if(on.changes, tr("Stash Changes…"), git::StashChanges)
        .icon(IconName::Stash)
        .entry_if(on.repo, tr("Unstash Changes…"), git::UnstashChanges);
    if on.resolve || facts.operation().is_some() {
        menu = operation_entries(menu, facts.operation(), on);
    }
    menu = menu
        .separator()
        .entry_if(on.diff, tr("Show Diff"), git::ShowDiff)
        .icon(IconName::Diff)
        .entry_if(on.rollback, tr("Rollback…"), RollbackFile)
        .icon(IconName::Rollback)
        .entry_if(on.history, tr("Show History"), git::ShowFileHistory)
        .icon(IconName::History)
        .entry_if(
            on.selection_history,
            tr("Show History for Selection"),
            git::ShowSelectionHistory,
        );
    menu = match annotated {
        true => menu.entry(tr("Close Annotations"), blame::CloseAnnotations),
        false => menu.entry_if(on.history, tr("Annotate with Git Blame"), git::Annotate),
    };
    menu.separator()
        .entry_if(on.changes, tr("Show Changes"), git::ToggleCommitWindow)
        .entry_if(on.repo, tr("Refresh"), git::Refresh)
}

fn facts(git: &GitStore, active: Option<&Path>, has_selection: bool) -> Facts {
    let heads = git.repos().iter().map(|repo| &repo.status.branch.head);
    Facts {
        has_repo: !git.repos().is_empty(),
        on_branch: heads.into_iter().any(Option::is_some),
        has_changes: !git.changes().is_empty(),
        has_conflicts: !git.conflicts().is_empty(),
        operations: git
            .repos_in_progress()
            .into_iter()
            .map(|repo| git.operation(repo).state)
            .collect(),
        file_in_repo: active.is_some_and(|path| git.repo_index(path).is_some()),
        file_status: active.and_then(|path| git.status_of(path)),
        has_selection,
    }
}

/// The branch of the active file's repository, or of the first one.
fn current_branch(git: &GitStore, active: Option<&Path>) -> Option<String> {
    let index = active.and_then(|path| git.repo_index(path)).unwrap_or(0);
    let status = &git.repos().get(index)?.status.branch;
    Some(
        status
            .head
            .clone()
            .unwrap_or_else(|| tr("detached HEAD").to_string()),
    )
}

/// Entries that resolve, conclude or undo an operation in progress.
fn operation_entries(menu: ContextMenu, state: Option<RepoState>, on: Available) -> ContextMenu {
    let mut menu = menu
        .separator()
        .entry_if(on.resolve, tr("Resolve Conflicts…"), git::ResolveConflicts)
        .icon(IconName::Warning);
    let (proceed, abort) = match state {
        Some(RepoState::Rebasing) => (Some(tr("Continue Rebase")), tr("Abort Rebase")),
        Some(RepoState::Merging) => (None, tr("Abort Merge")),
        Some(RepoState::CherryPicking) => {
            (Some(tr("Continue Cherry-Pick")), tr("Abort Cherry-Pick"))
        }
        Some(RepoState::Reverting) => (Some(tr("Continue Revert")), tr("Abort Revert")),
        _ => return menu,
    };
    if let Some(proceed) = proceed {
        menu = menu.entry_if(on.proceed, proceed, git::ContinueOperation);
    }
    if state == Some(RepoState::Rebasing) {
        menu = menu.entry(tr("Skip Commit"), git::SkipCommit);
    }
    menu.entry(abort, git::AbortOperation).danger()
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
