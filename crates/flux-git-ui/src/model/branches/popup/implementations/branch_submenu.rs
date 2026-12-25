//! The items of a branch's submenu.

use std::fmt::Display;

use flux_git::RefKind;
use gpui::Action;

use crate as git;
use crate::model::branches::popup::{BranchRow, SubItem};
use flux_base::i18n::trf;

// --- A branch's actions ---

/// The actions of a branch or a tag, in JetBrains' order (`None` — a separator). `current` is the
/// current branch's name, or the short hash of a detached HEAD.
pub(crate) fn submenu_items(branch: &BranchRow, current: &str) -> Vec<Option<SubItem>> {
    let mut items = Vec::new();
    match branch.kind {
        RefKind::Local if branch.current => {
            items.extend([new_branch(branch), None]);
            items.extend(update(branch));
            items.extend([push(branch), None, rename(branch)]);
        }
        RefKind::Local => {
            items.extend([checkout(branch), new_branch(branch)]);
            items.extend([checkout_and_rebase(branch, current), None]);
            items.extend(comparing(branch, current));
            items.extend([None, rebase(branch, current), merge(branch, current), None]);
            items.extend(update(branch));
            items.extend([push(branch), None, rename(branch), delete(branch)]);
        }
        RefKind::Remote => {
            items.extend([checkout(branch), new_branch(branch)]);
            items.extend([checkout_and_rebase(branch, current), None]);
            items.extend(comparing(branch, current));
            items.extend([None, rebase(branch, current), merge(branch, current)]);
            items.extend([pull(branch, current, true), pull(branch, current, false)]);
            items.extend([None, delete(branch)]);
        }
        RefKind::Tag => {
            items.extend([checkout(branch), new_branch(branch), None]);
            items.extend(comparing(branch, current));
            items.extend([None, merge(branch, current), None, delete(branch)]);
        }
    }
    tidy(items)
}

/// No separator twice, first or last (an item that didn't apply leaves two side by side).
fn tidy(items: Vec<Option<SubItem>>) -> Vec<Option<SubItem>> {
    let mut tidy: Vec<Option<SubItem>> = Vec::new();
    for item in items {
        if item.is_none() && tidy.last().is_none_or(Option::is_none) {
            continue;
        }
        tidy.push(item);
    }
    while tidy.last().is_some_and(Option::is_none) {
        tidy.pop();
    }
    tidy
}

/// The longest name an item shows whole.
const LONGEST_NAME: usize = 34;

/// A name with its middle left out when it is long: its prefix and its end tell branches apart.
fn shown(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= LONGEST_NAME {
        return name.to_string();
    }
    let kept = LONGEST_NAME - 1;
    let start: String = chars[..kept.div_ceil(2)].iter().collect();
    let end: String = chars[chars.len() - kept / 2..].iter().collect();
    format!("{start}…{end}")
}

fn item(label: &'static str, action: impl Action) -> Option<SubItem> {
    named(label, &[], action)
}

/// An item with branches' names in its label (`{0}`, `{1}`).
fn named(label: &'static str, names: &[&str], action: impl Action) -> Option<SubItem> {
    let text = |name: fn(&str) -> String| {
        let names: Vec<String> = names.iter().map(|each| name(each)).collect();
        let names: Vec<&dyn Display> = names.iter().map(|name| name as &dyn Display).collect();
        trf(label, &names)
    };
    let (label, whole) = (text(shown), text(str::to_string));
    Some(SubItem {
        whole: (whole != label).then_some(whole),
        label,
        action: Box::new(action),
        danger: false,
    })
}

fn checkout(branch: &BranchRow) -> Option<SubItem> {
    item(
        "Checkout",
        git::CheckoutRef {
            repo: branch.repo,
            name: branch.name.clone(),
            kind: branch.kind,
        },
    )
}

fn new_branch(branch: &BranchRow) -> Option<SubItem> {
    named(
        "New Branch from '{0}'…",
        &[&branch.name],
        git::NewBranchFrom {
            repo: branch.repo,
            start: branch.name.clone(),
        },
    )
}

fn checkout_and_rebase(branch: &BranchRow, current: &str) -> Option<SubItem> {
    named(
        "Checkout and Rebase onto '{0}'",
        &[current],
        git::CheckoutAndRebase {
            repo: branch.repo,
            branch: branch.name.clone(),
            onto: current.to_string(),
        },
    )
}

/// With the current branch, with the working tree.
fn comparing(branch: &BranchRow, current: &str) -> [Option<SubItem>; 2] {
    let (repo, name) = (branch.repo, branch.name.clone());
    [
        named(
            "Compare with '{0}'",
            &[current],
            git::CompareWithCurrent {
                repo,
                name: name.clone(),
            },
        ),
        item(
            "Show Diff with Working Tree",
            git::DiffWithWorkingTree { repo, name },
        ),
    ]
}

fn rebase(branch: &BranchRow, current: &str) -> Option<SubItem> {
    named(
        "Rebase '{0}' onto '{1}'",
        &[current, &branch.name],
        git::RebaseOnto {
            repo: branch.repo,
            onto: branch.name.clone(),
        },
    )
}

fn merge(branch: &BranchRow, current: &str) -> Option<SubItem> {
    named(
        "Merge '{0}' into '{1}'",
        &[&branch.name, current],
        git::MergeRef {
            repo: branch.repo,
            name: branch.name.clone(),
        },
    )
}

fn pull(branch: &BranchRow, current: &str, rebase: bool) -> Option<SubItem> {
    let label = if rebase {
        "Pull into '{0}' Using Rebase"
    } else {
        "Pull into '{0}' Using Merge"
    };
    named(
        label,
        &[current],
        git::PullRef {
            repo: branch.repo,
            name: branch.name.clone(),
            rebase,
        },
    )
}

/// Only a branch that follows another one is updated: nothing for the rest.
fn update(branch: &BranchRow) -> Option<Option<SubItem>> {
    branch.upstream.as_ref()?;
    Some(item(
        "Update",
        git::UpdateBranch {
            repo: branch.repo,
            name: branch.name.clone(),
        },
    ))
}

fn push(branch: &BranchRow) -> Option<SubItem> {
    item(
        "Push…",
        git::PushBranch {
            repo: branch.repo,
            name: branch.name.clone(),
        },
    )
}

fn rename(branch: &BranchRow) -> Option<SubItem> {
    item(
        "Rename…",
        git::RenameBranch {
            repo: branch.repo,
            name: branch.name.clone(),
        },
    )
}

fn delete(branch: &BranchRow) -> Option<SubItem> {
    let delete = item(
        "Delete",
        git::DeleteRef {
            repo: branch.repo,
            name: branch.name.clone(),
            kind: branch.kind,
        },
    );
    delete.map(|item| SubItem {
        danger: true,
        ..item
    })
}
