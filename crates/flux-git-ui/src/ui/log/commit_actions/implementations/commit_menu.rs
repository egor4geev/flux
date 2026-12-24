//! The context menu of the selected commits: the operations that apply to them.

use gpui::Action;

use crate::actions::CopyRevisionNumber;
use crate::log::LogSelection;
use crate::model::log::commit_actions::{CommitAction, MenuItem, applicable, menu_items, short};
use crate::model::log::view::labels_at;
use crate::{self as git, GitStore};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::trn;

/// Adds the operations on the selected commits to `menu`; `git` tells what applies (the current branch, HEAD, an
/// operation in progress), `model::log::commit_actions::menu_items` — in what order.
pub fn commit_menu(menu: ContextMenu, selection: &LogSelection, git: &GitStore) -> ContextMenu {
    let Some(first) = selection.commits.first() else {
        return menu;
    };
    let several = selection.commits.len() > 1;
    let refs: Vec<_> = labels_at(&git.refs(selection.repo), &first.oid)
        .into_iter()
        .filter(|label| !label.current)
        .map(|label| (label.name.to_string(), label.kind))
        .collect();
    let title = match several {
        true => trn(selection.commits.len(), "{n} commit", "{n} commits"),
        false => format!("{} · {}", short(&first.oid), first.summary),
    };
    let items = menu_items(&applicable(selection, git), &refs);
    items.into_iter().fold(menu.title(title), |menu, item| {
        let MenuItem {
            action,
            enabled,
            starts_group,
        } = item;
        let menu = if starts_group { menu.separator() } else { menu };
        let send = action_of(&action, selection);
        let menu = menu.boxed_entry_if(enabled, action.label(several), send);
        let menu = match action.icon() {
            Some(icon) => menu.icon(icon),
            None => menu,
        };
        match action {
            CommitAction::Drop => menu.danger(),
            _ => menu,
        }
    })
}

/// What an entry sends to the window.
fn action_of(action: &CommitAction, selection: &LogSelection) -> Box<dyn Action> {
    let repo = selection.repo;
    let oids: Vec<String> = selection.commits.iter().map(|c| c.oid.clone()).collect();
    let oid = oids.first().cloned().unwrap_or_default();
    // The oldest selected commit takes the others (`oids` are newest first).
    let meld = |squash| {
        let (target, rest) = match oids.split_last() {
            Some((target, rest)) => (target.clone(), rest.to_vec()),
            None => (oid.clone(), Vec::new()),
        };
        git::MeldCommits {
            repo,
            target,
            oids: rest,
            squash,
        }
    };
    match action {
        CommitAction::CopyHash => Box::new(CopyRevisionNumber { oids }),
        CommitAction::CherryPick => Box::new(git::CherryPick { repo, oids }),
        CommitAction::CompareWithLocal => Box::new(git::DiffWithWorkingTree { repo, name: oid }),
        CommitAction::Checkout => Box::new(git::CheckoutCommit { repo, oid }),
        CommitAction::CheckoutRef(name, kind) => Box::new(git::CheckoutRef {
            repo,
            name: name.clone(),
            kind: *kind,
        }),
        CommitAction::NewBranch => Box::new(git::NewBranchFrom { repo, start: oid }),
        CommitAction::NewTag => Box::new(git::NewTagAt { repo, oid }),
        CommitAction::Reset => Box::new(git::ResetToCommit { repo, oid }),
        CommitAction::Revert => Box::new(git::RevertCommits { repo, oids }),
        CommitAction::Undo => Box::new(git::UndoCommit { repo, oid }),
        CommitAction::Reword => Box::new(git::EditCommitMessage { repo, oid }),
        CommitAction::Fixup => Box::new(meld(false)),
        CommitAction::Squash => Box::new(meld(true)),
        CommitAction::Drop => Box::new(git::DropCommits { repo, oids }),
        CommitAction::Rebase => Box::new(git::InteractiveRebase { repo, oid }),
        CommitAction::Parent => Box::new(git::ShowCommitInLog {
            repo,
            oid: selection.commits[0]
                .parents
                .first()
                .cloned()
                .unwrap_or_default(),
        }),
    }
}
