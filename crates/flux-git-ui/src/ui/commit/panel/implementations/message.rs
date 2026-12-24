//! The message field: what comes into it by itself (a merge's message, a template, the last commit's one) and by hand.

use crate::ui::commit::panel::CommitPanel;
use crate::{CheckState, GitEvent};
use flux_base::i18n::tr;
use flux_base::motion::{self};
use flux_core::Rope;
use flux_editor::rename::difference;
use flux_git::RepoState;
use gpui::prelude::*;
use gpui::{App, Context};
use std::time::Instant;

impl CommitPanel {
    /// A merge in progress puts git's message into an empty field (and Amend can't go with it);
    /// when the merge is over, an unedited message goes away.
    pub(in crate::ui::commit::panel) fn follow_merge(&mut self, cx: &mut Context<Self>) {
        let merge_message = {
            let git = self.git.read(cx);
            git.repos_in_progress().into_iter().find_map(|repo| {
                let operation = git.operation(repo);
                (operation.state == RepoState::Merging)
                    .then(|| operation.message.clone().unwrap_or_default())
            })
        };
        match merge_message {
            Some(message) => {
                if self.amend {
                    self.amend = false;
                    if self.amend_message.take().as_deref() == Some(self.message_text(cx).as_str())
                    {
                        self.set_message("", cx);
                    }
                }
                if self.merge_message.is_none()
                    && !message.is_empty()
                    && self.message_text(cx).trim().is_empty()
                {
                    self.set_message(&message, cx);
                    self.merge_message = Some(message);
                }
            }
            None => {
                if let Some(message) = self.merge_message.take()
                    && self.message_text(cx) == message
                {
                    self.set_message("", cx);
                }
            }
        }
    }

    /// A plugin's commit message template (API 0.3, part 10.3 — an active task's "TRACK-142 Fix the
    /// sign-in"): it fills an empty field when it comes, changes, or after a commit, and goes away
    /// with its task while unedited, as a merge's message. Not during a merge (its message comes
    /// first) or Amend.
    pub(in crate::ui::commit::panel) fn follow_template(&mut self, cx: &mut Context<Self>) {
        if self.merge_message.is_some() || self.amend {
            return;
        }
        let template = self
            .git
            .read(cx)
            .commit_template()
            .map(|template| template.text.clone());
        if template == self.template_offered {
            return;
        }
        let text = self.message_text(cx);
        if text.trim().is_empty() || self.template_offered.as_deref() == Some(text.as_str()) {
            self.set_message(template.as_deref().unwrap_or(""), cx);
        }
        self.template_offered = template;
    }

    /// The field holds the template's text as it was offered: Amend may replace it.
    pub(in crate::ui::commit::panel) fn holds_template(&self, cx: &App) -> bool {
        self.template_offered.as_deref() == Some(self.message_text(cx).as_str())
    }

    /// A message generated with Claude starts with the template's prefix ("TRACK-142").
    pub(in crate::ui::commit::panel) fn with_template_prefix(
        &self,
        message: String,
        cx: &App,
    ) -> String {
        let prefix = self
            .git
            .read(cx)
            .commit_template()
            .and_then(|template| template.prefix.clone());
        match prefix {
            Some(prefix) if !message.starts_with(prefix.as_str()) => format!("{prefix} {message}"),
            _ => message,
        }
    }

    /// Repositories in the middle of a merge: their commit concludes it.
    pub(in crate::ui::commit::panel) fn merging_repos(&self, cx: &App) -> Vec<usize> {
        let git = self.git.read(cx);
        git.repos_in_progress()
            .into_iter()
            .filter(|&repo| git.operation(repo).state == RepoState::Merging)
            .collect()
    }

    pub(in crate::ui::commit::panel) fn message_text(&self, cx: &App) -> String {
        self.message.read(cx).document().text().to_string()
    }

    /// Puts a message into the field (Amend, the history, a merge's message): one undoable edit,
    /// and the field shows its start (a long first line doesn't leave it scrolled to its end). The
    /// new text fades in (typing never comes here).
    pub fn set_message(&mut self, text: &str, cx: &mut Context<Self>) {
        let replaced = self.message.update(cx, |editor, cx| {
            let new = Rope::from_str(text);
            let Some((range, text)) = difference(editor.document().text(), &new) else {
                return false;
            };
            editor.replace_ranges(vec![(range, text)], cx);
            editor
                .document_mut()
                .set_selection(flux_core::Selection::point(0));
            editor.set_scroll_offset(gpui::point(0., 0.));
            editor.clear_autoscroll();
            cx.notify();
            true
        });
        if replaced && motion::enabled() {
            self.message_replaced = Some(Instant::now());
            cx.notify();
        }
    }

    /// The repository whose history and last commit the message field uses: of the first checked
    /// change, otherwise the first repository.
    pub(in crate::ui::commit::panel) fn message_repo(&self, cx: &App) -> Option<flux_git::Repo> {
        let git = self.git.read(cx);
        let repo = self
            .changes
            .iter()
            .find(|change| git.check_state(change) != CheckState::Unchecked)
            .map(|change| change.repo)
            .unwrap_or(0);
        git.repos().get(repo).map(|entry| entry.repo.clone())
    }

    /// Amend on: the last commit's message comes into an empty field. Off: it goes away again,
    /// unless it was edited. Not while a merge is in progress: its commit concludes the merge.
    pub(in crate::ui::commit::panel) fn toggle_amend(&mut self, cx: &mut Context<Self>) {
        if !self.amend && !self.merging_repos(cx).is_empty() {
            let message = tr("A merge is in progress: commit it instead of amending");
            return self.report(GitEvent::Message(message.into()), cx);
        }
        self.amend = !self.amend;
        cx.notify();
        if !self.amend {
            if self.amend_message.take().as_deref() == Some(self.message_text(cx).as_str()) {
                self.set_message("", cx);
                // The template comes back into the emptied field.
                self.template_offered = None;
                self.follow_template(cx);
            }
            return;
        }
        // An unedited template gives way to the last commit's message.
        if !self.message_text(cx).trim().is_empty() && !self.holds_template(cx) {
            return;
        }
        let Some(repo) = self.message_repo(cx) else {
            return;
        };
        let read = cx.background_spawn(async move { flux_git::head_message(&repo) });
        cx.spawn(async move |this, cx| {
            let Ok(Some(message)) = read.await else {
                return;
            };
            this.update(cx, |this, cx| {
                let free = this.message_text(cx).trim().is_empty() || this.holds_template(cx);
                if this.amend && free {
                    this.set_message(&message, cx);
                    this.amend_message = Some(message);
                }
            })
            .ok();
        })
        .detach();
    }
}
