//! The context menu of the selected commits: the operations that apply to them.

use flux_git::RepoState;

use crate::base::context_menu::ContextMenu;
use crate::git::actions::CopyRevisionNumber;
use crate::git::log::LogSelection;
use crate::git::ui::log::commit_actions::Applicable;
use crate::git::{self, GitStore};
use crate::i18n::tr;

fn applicable(selection: &LogSelection, git: &GitStore) -> Applicable {
    let entry = git.repos().get(selection.repo);
    let branch = entry.map(|entry| &entry.status.branch);
    let head = branch.and_then(|branch| branch.oid.clone());
    let first = selection.commits.first();
    Applicable {
        single: selection.commits.len() == 1,
        idle: git.operation(selection.repo).state == RepoState::Normal,
        on_branch: branch.is_some_and(|branch| branch.head.is_some()),
        has_merge: selection.commits.iter().any(|c| c.parents.len() > 1),
        is_head: selection.commits.len() == 1 && first.map(|c| &c.oid) == head.as_ref(),
        has_parent: first.is_some_and(|c| !c.parents.is_empty()),
    }
}

/// The context menu of selected commits; `git` tells what applies (the current branch, HEAD, an
/// operation in progress). Rewriting history needs a branch, no operation in progress and no merge
/// commits; whether the commits are on the current branch is checked by the operation itself.
pub fn commit_menu(menu: ContextMenu, selection: &LogSelection, git: &GitStore) -> ContextMenu {
    let Some(first) = selection.commits.first() else {
        return menu;
    };
    let repo = selection.repo;
    let oid = first.oid.clone();
    let oids: Vec<String> = selection.commits.iter().map(|c| c.oid.clone()).collect();
    let can = applicable(selection, git);
    let rewrite = can.idle && can.on_branch && !can.has_merge;
    let several = selection.commits.len() > 1;
    // The oldest selected commit takes the others (`oids` are newest first).
    let (target, rest) = match oids.split_last() {
        Some((target, rest)) => (target.clone(), rest.to_vec()),
        None => (oid.clone(), Vec::new()),
    };
    menu.entry(
        tr("Copy Revision Number"),
        CopyRevisionNumber { oids: oids.clone() },
    )
    .entry_if(
        can.idle && !can.is_head,
        tr("Cherry-Pick"),
        git::CherryPick {
            repo,
            oids: oids.clone(),
        },
    )
    .separator()
    .entry_if(
        can.single,
        tr("Checkout Revision"),
        git::CheckoutCommit {
            repo,
            oid: oid.clone(),
        },
    )
    .entry_if(
        can.single,
        tr("Compare with Local"),
        git::DiffWithWorkingTree {
            repo,
            name: oid.clone(),
        },
    )
    .separator()
    .entry_if(
        can.single && can.idle,
        tr("Reset Current Branch to Here…"),
        git::ResetToCommit {
            repo,
            oid: oid.clone(),
        },
    )
    .entry_if(
        can.idle && !can.has_merge,
        if several {
            tr("Revert Commits")
        } else {
            tr("Revert Commit")
        },
        git::RevertCommits {
            repo,
            oids: oids.clone(),
        },
    )
    .entry_if(
        can.is_head && can.idle && can.on_branch && !can.has_merge && can.has_parent,
        tr("Undo Commit…"),
        git::UndoCommit {
            repo,
            oid: oid.clone(),
        },
    )
    .separator()
    .entry_if(
        can.single && rewrite,
        tr("Edit Commit Message…"),
        git::EditCommitMessage {
            repo,
            oid: oid.clone(),
        },
    )
    .entry_if(
        several && rewrite,
        tr("Fixup Commits"),
        git::MeldCommits {
            repo,
            target: target.clone(),
            oids: rest.clone(),
            squash: false,
        },
    )
    .entry_if(
        several && rewrite,
        tr("Squash Commits…"),
        git::MeldCommits {
            repo,
            target,
            oids: rest,
            squash: true,
        },
    )
    .entry_if(
        rewrite,
        if several {
            tr("Drop Commits")
        } else {
            tr("Drop Commit")
        },
        git::DropCommits {
            repo,
            oids: oids.clone(),
        },
    )
    .entry_if(
        can.single && rewrite,
        tr("Interactively Rebase from Here…"),
        git::InteractiveRebase {
            repo,
            oid: oid.clone(),
        },
    )
    .separator()
    .entry_if(
        can.single,
        tr("New Branch…"),
        git::NewBranchFrom {
            repo,
            start: oid.clone(),
        },
    )
    .entry_if(
        can.single,
        tr("New Tag…"),
        git::NewTagAt {
            repo,
            oid: oid.clone(),
        },
    )
    .separator()
    .entry_if(
        can.single && can.has_parent,
        tr("Go to Parent Commit"),
        git::ShowCommitInLog {
            repo,
            oid: first.parents.first().cloned().unwrap_or_default(),
        },
    )
}
