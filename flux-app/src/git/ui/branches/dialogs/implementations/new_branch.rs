//! New Branch: creating a branch, checking its name, the most common prefixes.

use std::collections::HashSet;

use gpui::{Context, SharedString, Window};

use crate::base::notifications::Notification;
use crate::git::ui::branches::dialogs::{
    Done, NewBranchDialog, Then, in_the_way, notify, notify_error, run_checkout, titled,
};
use crate::git::{CheckoutMode, CheckoutTarget};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- New Branch ---

/// The New Branch dialog: `start` is what the branch starts from, `name` a name to begin with.
pub(in crate::git::ui::branches::dialogs) fn new_branch(
    workspace: &mut Workspace,
    repo: usize,
    start: String,
    name: Option<String>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    if git.read(cx).repos().get(repo).is_none() {
        return workspace.show_message(tr("No Git repository").into(), cx);
    }
    // From a remote branch, the local branch of the same name is the usual choice.
    let initial = name.unwrap_or_else(|| {
        let refs = git.read(cx).refs(repo);
        match refs.remote(&start) {
            Some(remote) => remote.short_name().to_string(),
            None => String::new(),
        }
    });
    let weak = cx.weak_entity();
    workspace.toggle_dialog(window, cx, move |window, cx| {
        NewBranchDialog::new(weak, git, repo, start, &initial, window, cx)
    });
}

/// Creates a branch; one that can't be checked out because of local changes is created, then
/// checked out the smart way (the question).
#[allow(clippy::too_many_arguments)]
pub(in crate::git::ui::branches::dialogs) fn create_branch(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    start: String,
    checkout: bool,
    overwrite: bool,
    done: Done,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let task = workspace.git().update(cx, |git, cx| {
        git.create_branch(repo, &name, &start, checkout, overwrite, cx)
    });
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(()) => {
                let title = if checkout {
                    trf("Checked out new branch '{0}' from '{1}'", &[&name, &start])
                } else {
                    trf("Created branch '{0}' from '{1}'", &[&name, &start])
                };
                let title = titled(this.git().read(cx), repo, title);
                notify(this, Notification::success(title), cx);
                done.finish(Ok(()));
            }
            Err(error) => match in_the_way(&error, &name) {
                // Nobody is at the computer: `checkout -b` changed nothing, and nothing is asked.
                Some(why) if done.quiet && checkout => done.finish(Err(why)),
                _ if checkout
                    && flux_git::blocked_by(&error)
                        .is_some_and(|blocked| !blocked.local.is_empty()) =>
                {
                    create_then_checkout(this, repo, name, start, overwrite, done, window, cx)
                }
                _ => {
                    notify_error(this, repo, tr("Branch not created"), &error, cx);
                    done.finish(Err(error.to_string()));
                }
            },
        })
        .ok();
    })
    .detach();
}

#[allow(clippy::too_many_arguments)]
fn create_then_checkout(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    start: String,
    overwrite: bool,
    done: Done,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let task = workspace.git().update(cx, |git, cx| {
        git.create_branch(repo, &name, &start, false, overwrite, cx)
    });
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(()) => run_checkout(
                this,
                repo,
                CheckoutTarget::Local(name),
                CheckoutMode::Normal,
                Then::Report,
                done,
                window,
                cx,
            ),
            Err(error) => {
                notify_error(this, repo, tr("Branch not created"), &error, cx);
                done.finish(Err(error.to_string()));
            }
        })
        .ok();
    })
    .detach();
}

/// The most common prefixes of a repository's branches ("feature/", "bugfix/"), at most `limit`.
pub(crate) fn common_prefixes<'a>(
    names: impl Iterator<Item = &'a str>,
    limit: usize,
) -> Vec<String> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for name in names {
        let Some((prefix, _)) = name.split_once('/') else {
            continue;
        };
        let prefix = format!("{prefix}/");
        match counts.iter_mut().find(|(known, _)| *known == prefix) {
            Some((_, count)) => *count += 1,
            None => counts.push((prefix, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts
        .into_iter()
        .take(limit)
        .map(|(prefix, _)| prefix)
        .collect()
}

/// What is wrong with a new branch's name, if anything: git's rules, an existing branch (fine when
/// overwriting, but never the current one).
pub(crate) fn new_branch_error(
    name: &str,
    existing: &HashSet<String>,
    current: Option<&str>,
    overwrite: bool,
) -> Option<SharedString> {
    if let Err(reason) = flux_git::check_branch_name(name) {
        return Some(tr(reason).to_string().into());
    }
    if existing.contains(name) {
        if current == Some(name) {
            return Some(trf("'{0}' is the current branch", &[&name]).into());
        }
        if !overwrite {
            return Some(trf("Branch '{0}' already exists", &[&name]).into());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::ui::branches::dialogs::rename_error;

    fn names(list: &[&str]) -> HashSet<String> {
        list.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn new_branch_names_are_checked() {
        let existing = names(&["main", "feature/a"]);
        assert_eq!(
            new_branch_error("feature/b", &existing, Some("main"), false),
            None
        );
        assert!(new_branch_error("", &existing, Some("main"), false).is_some());
        assert!(new_branch_error("a b", &existing, Some("main"), false).is_some());
        // Taken: an error unless overwritten; the current branch never.
        assert!(new_branch_error("feature/a", &existing, Some("main"), false).is_some());
        assert_eq!(
            new_branch_error("feature/a", &existing, Some("main"), true),
            None
        );
        assert!(new_branch_error("main", &existing, Some("main"), true).is_some());
    }

    #[test]
    fn renames_need_a_free_new_name() {
        let existing = names(&["main", "dev"]);
        assert!(rename_error("dev2", "dev", &existing).is_ok());
        assert!(rename_error("dev", "dev", &existing).is_err());
        assert!(rename_error("main", "dev", &existing).is_err());
        assert!(rename_error("bad..name", "dev", &existing).is_err());
    }

    #[test]
    fn prefixes_are_the_most_common_first() {
        let branches = [
            "main",
            "feature/a",
            "feature/b",
            "bugfix/x",
            "jd/2026.1",
            "feature/c",
            "bugfix/y",
        ];
        assert_eq!(
            common_prefixes(branches.iter().copied(), 2),
            ["feature/", "bugfix/"]
        );
        assert!(common_prefixes(["main", "dev"].iter().copied(), 4).is_empty());
    }
}
