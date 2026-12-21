//! New Tag at a commit.

use super::cherry_pick_and_revert::create_tag;
use gpui::{Context, Entity, Window};

use crate::base::input_dialog::InputDialog;
use crate::base::notifications::Notification;
use crate::git::GitStore;
use crate::git::model::log::commit_actions::short;
use crate::git::ui::log::commit_actions::{notify, notify_error};
use crate::i18n::{tr, trf};

// --- New Tag ---

/// Builds the "New Tag" input dialog for creating a tag at `oid`.
pub fn new_tag_dialog(
    git: Entity<GitStore>,
    repo: usize,
    oid: String,
    window: &mut Window,
    cx: &mut Context<InputDialog>,
) -> InputDialog {
    let validate_git = git.clone();
    InputDialog::new(tr("New Tag"), tr("Tag name"), window, cx)
        .subtitle(trf("at {0}", &[&short(&oid)]))
        .checkbox(tr("Overwrite existing tag"), false)
        .confirm_label(tr("Create"))
        .validate(
            move |name, checks, cx| {
                if name.is_empty() {
                    return Err(tr("Enter a tag name").into());
                }
                flux_git::check_branch_name(name)
                    .map_err(|reason| -> gpui::SharedString { tr(reason).into() })?;
                let exists = validate_git
                    .read(cx)
                    .refs(repo)
                    .tags
                    .iter()
                    .any(|tag| tag.name == name);
                if exists && !checks.first().copied().unwrap_or(false) {
                    return Err(trf("Tag '{0}' already exists", &[&name]).into());
                }
                Ok(())
            },
            cx,
        )
        .on_confirm(move |name, checks, window, cx| {
            let force = checks.first().copied().unwrap_or(false);
            let task = git.update(cx, |git, cx| {
                create_tag(git, repo, name.clone(), oid.clone(), force, cx)
            });
            window
                .spawn(cx, async move |cx| {
                    let result = task.await;
                    cx.update(|_, cx| match result {
                        Ok(()) => {
                            let title = trf("Created tag '{0}' at {1}", &[&name, &short(&oid)]);
                            notify(&git, repo, Notification::success(title), cx)
                        }
                        Err(error) => notify_error(&git, repo, tr("Tag not created"), &error, cx),
                    })
                    .ok();
                })
                .detach();
        })
}
