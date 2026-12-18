//! Branches for plugins (API 0.3): a new branch, a checkout.

use flux_git::Refs;
use gpui::{Context, Window};

use crate::git::ui::branches::dialogs::{Done, Then, create_branch, run_checkout};
use crate::git::{CheckoutMode, CheckoutTarget};
use crate::workspace::Workspace;

// --- For plugins (API 0.3, part 10.3) ---

/// A plugin's `git.new-branch`: `name` from `start` (none — the current branch), checked out as
/// New Branch… does it — local changes come along, Smart Checkout asks when they're in the way
/// (a quiet `done`: the branch isn't made, and `done` hears why); `done` hears how it ended.
#[allow(clippy::too_many_arguments)]
pub(crate) fn new_branch_for_plugin(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    start: Option<String>,
    done: Done,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let start = start.unwrap_or_else(|| {
        workspace
            .git()
            .read(cx)
            .current_branch(repo)
            .unwrap_or_else(|| "HEAD".into())
    });
    create_branch(workspace, repo, name, start, true, false, done, window, cx)
}

/// A plugin's `git.checkout`: a local branch; a remote one ("origin/x") as the local branch of its
/// name — the one there is, or a new one tracking it — with the branches popup's questions (none
/// for a quiet `done`) and messages; `done` hears how it ended. `refs` — the repository's
/// branches, read just now.
pub(crate) fn checkout_for_plugin(
    workspace: &mut Workspace,
    repo: usize,
    branch: String,
    refs: &Refs,
    done: Done,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let target = match (refs.local(&branch), refs.remote(&branch)) {
        (Some(local), _) if local.current => return done.finish(Ok(())),
        (Some(_), _) => CheckoutTarget::Local(branch),
        (None, Some(remote)) => {
            let local = remote.short_name().to_string();
            match refs.local(&local) {
                Some(existing) if existing.current => return done.finish(Ok(())),
                Some(_) => CheckoutTarget::Local(local),
                None => CheckoutTarget::Remote {
                    remote_branch: branch,
                    local,
                },
            }
        }
        (None, None) => return done.finish(Err(format!("No branch '{branch}'"))),
    };
    run_checkout(
        workspace,
        repo,
        target,
        CheckoutMode::Normal,
        Then::Report,
        done,
        window,
        cx,
    )
}
