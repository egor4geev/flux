//! Rolling an agent's files back to their text before it.

use crate::Change;
use crate::api::CommitPanelEvent;
use crate::model::commit::panel::{AgentTarget, file_name};
use crate::services::commit::panel::restore_originals;
use crate::ui::commit::panel::{CommitPanel, LISTED_FILES, follow_rollback};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf, trn};
use flux_base::notifications::Notification;
use gpui::prelude::*;
use gpui::{Context, EntityId, Window};
use std::path::PathBuf;
use std::sync::Arc;

impl CommitPanel {
    /// ⌥⌘Z in a Claude changelist: the selected files get their text before Claude (a file Claude
    /// created goes to the Trash), after a question; open documents follow (one undoable edit,
    /// saved) and the files leave the changelist.
    pub(in crate::ui::commit::panel) fn rollback_claude(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let targets = self.selected_claude_files(cx);
        if targets.is_empty() {
            return;
        }
        // The session's agent names the changes (a selected file's session is one of the groups).
        let Some(agent_name) = targets
            .first()
            .and_then(|t| self.claude_groups.agent(t.session))
            .map(|(_, name)| name.to_string())
        else {
            return;
        };
        let answer = rollback_question(&targets, &agent_name).show(window, cx);
        cx.spawn(async move |this, cx| {
            if answer.await != Some(0) {
                return;
            }
            let jobs: Vec<(PathBuf, Option<Arc<str>>)> = targets
                .iter()
                .map(|target| (target.change.path.clone(), target.original.clone()))
                .collect();
            let errors = cx
                .background_spawn(async move { restore_originals(&jobs) })
                .await;
            this.update(cx, |this, cx| {
                this.claude_rolled_back(&targets, &agent_name, &errors, cx)
            })
            .ok();
        })
        .detach();
    }

    /// The files are back: the documents follow, the sessions forget them, and it is said.
    fn claude_rolled_back(
        &mut self,
        targets: &[AgentTarget],
        agent_name: &str,
        errors: &[String],
        cx: &mut Context<Self>,
    ) {
        let changes: Vec<Change> = targets.iter().map(|target| target.change.clone()).collect();
        let removed = follow_rollback(&self.git, &changes, cx);
        let mut by_session: Vec<(EntityId, Vec<PathBuf>)> = Vec::new();
        for target in targets {
            match by_session.iter_mut().find(|(id, _)| *id == target.session) {
                Some((_, paths)) => paths.push(target.path.clone()),
                None => by_session.push((target.session, vec![target.path.clone()])),
            }
        }
        for (session, paths) in by_session {
            self.forget_claude_files(session, &paths, cx);
        }
        self.git.update(cx, |git, cx| git.refresh(cx));
        let notification = if errors.is_empty() {
            Notification::success(match changes.as_slice() {
                [change] => trf(
                    "Rolled back {0}'s changes: {1}",
                    &[&agent_name, &file_name(&change.path)],
                ),
                _ => trf(
                    "Rolled back {0}'s changes in {1}",
                    &[&agent_name, &trn(changes.len(), "{n} file", "{n} files")],
                ),
            })
        } else {
            Notification::error(trf("Couldn't roll back {0}'s changes", &[&agent_name]))
                .body(errors.join("\n"))
        };
        self.git.update(cx, |git, cx| git.notify(notification, cx));
        if !removed.is_empty() {
            cx.emit(CommitPanelEvent::Removed(removed));
        }
    }
}

/// The question before it: the files, and that the created ones go to the Trash.
fn rollback_question(targets: &[AgentTarget], agent_name: &str) -> Dialog {
    let created = targets.iter().any(|target| target.original.is_none());
    let question = match targets {
        [target] => trf(
            "Roll back {0}'s changes in “{1}”?",
            &[&agent_name, &file_name(&target.change.path)],
        ),
        _ => trf(
            "Roll back {0}'s changes {1}?",
            &[
                &agent_name,
                &trn(targets.len(), "in {n} file", "in {n} files"),
            ],
        ),
    };
    let mut message = trf(
        "The files get back their text from before {0} changed them.",
        &[&agent_name],
    );
    if created {
        message.push(' ');
        message.push_str(&trf(
            "Files {0} created are moved to the Trash.",
            &[&agent_name],
        ));
    }
    let mut files = targets
        .iter()
        .take(LISTED_FILES)
        .map(|target| target.change.relative.clone())
        .collect::<Vec<_>>()
        .join("\n");
    if targets.len() > LISTED_FILES {
        files.push('\n');
        files.push_str(&trf("and {0} more", &[&(targets.len() - LISTED_FILES)]));
    }
    Dialog::warning(question)
        .message(message)
        .details(files)
        .danger(tr("Rollback"))
        .cancel(tr("Cancel"))
}
