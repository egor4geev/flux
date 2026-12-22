//! The items of a branch's submenu.

use flux_git::RefKind;
use gpui::Action;

use crate as git;
use crate::model::branches::popup::{BranchRow, SubItem};
use flux_base::i18n::{tr, trf};

// --- A branch's actions ---

/// The actions of a branch or a tag, in JetBrains' order (`None` — a separator). `current` is the
/// current branch's name, or the short hash of a detached HEAD.
pub(crate) fn submenu_items(branch: &BranchRow, current: &str) -> Vec<Option<SubItem>> {
    let repo = branch.repo;
    let name = branch.name.clone();
    let item = |label: String, action: Box<dyn Action>| Some(SubItem { label, action });
    let checkout = item(
        tr("Checkout").into(),
        Box::new(git::CheckoutRef {
            repo,
            name: name.clone(),
            kind: branch.kind,
        }),
    );
    let new_branch = item(
        trf("New Branch from '{0}'…", &[&name]),
        Box::new(git::NewBranchFrom {
            repo,
            start: name.clone(),
        }),
    );
    let checkout_rebase = item(
        trf("Checkout and Rebase onto '{0}'", &[&current]),
        Box::new(git::CheckoutAndRebase {
            repo,
            branch: name.clone(),
            onto: current.to_string(),
        }),
    );
    let compare = item(
        trf("Compare with '{0}'", &[&current]),
        Box::new(git::CompareWithCurrent {
            repo,
            name: name.clone(),
        }),
    );
    let diff = item(
        tr("Show Diff with Working Tree").into(),
        Box::new(git::DiffWithWorkingTree {
            repo,
            name: name.clone(),
        }),
    );
    let rebase = item(
        trf("Rebase '{0}' onto '{1}'", &[&current, &name]),
        Box::new(git::RebaseOnto {
            repo,
            onto: name.clone(),
        }),
    );
    let merge = item(
        trf("Merge '{0}' into '{1}'", &[&name, &current]),
        Box::new(git::MergeRef {
            repo,
            name: name.clone(),
        }),
    );
    let update = branch.upstream.is_some().then(|| {
        item(
            tr("Update").into(),
            Box::new(git::UpdateBranch {
                repo,
                name: name.clone(),
            }),
        )
    });
    let push = item(
        tr("Push…").into(),
        Box::new(git::PushBranch {
            repo,
            name: name.clone(),
        }),
    );
    let rename = item(
        tr("Rename…").into(),
        Box::new(git::RenameBranch {
            repo,
            name: name.clone(),
        }),
    );
    let delete = item(
        tr("Delete").into(),
        Box::new(git::DeleteRef {
            repo,
            name: name.clone(),
            kind: branch.kind,
        }),
    );
    let mut items = Vec::new();
    match branch.kind {
        RefKind::Local if branch.current => {
            items.push(new_branch);
            items.push(None);
            items.extend(update);
            items.push(push);
            items.push(None);
            items.push(rename);
        }
        RefKind::Local => {
            items.extend([
                checkout,
                new_branch,
                checkout_rebase,
                None,
                compare,
                diff,
                None,
            ]);
            items.extend([rebase, merge, None]);
            items.extend(update);
            items.extend([push, None, rename, delete]);
        }
        RefKind::Remote => {
            let pull = |rebase: bool, label: String| {
                item(
                    label,
                    Box::new(git::PullRef {
                        repo,
                        name: name.clone(),
                        rebase,
                    }),
                )
            };
            items.extend([
                checkout,
                new_branch,
                checkout_rebase,
                None,
                compare,
                diff,
                None,
            ]);
            items.extend([
                rebase,
                merge,
                pull(true, trf("Pull into '{0}' Using Rebase", &[&current])),
                pull(false, trf("Pull into '{0}' Using Merge", &[&current])),
                None,
                delete,
            ]);
        }
        RefKind::Tag => {
            items.extend([checkout, new_branch, None, compare, diff, None, merge, None]);
            items.push(delete);
        }
    }
    // No separator twice, first or last (an item that didn't apply leaves two side by side).
    let mut cleaned: Vec<Option<SubItem>> = Vec::new();
    for item in items {
        if item.is_none() && cleaned.last().is_none_or(Option::is_none) {
            continue;
        }
        cleaned.push(item);
    }
    while cleaned.last().is_some_and(Option::is_none) {
        cleaned.pop();
    }
    cleaned
}
