//! The message an agent writes.

use crate::model::commit::panel::{MessageFile, checkable, clean_message, partial_content};
use crate::services::commit::panel::ask_commit_message;
use crate::ui::commit::panel::CommitPanel;
use crate::{Change, CheckState, GitEvent};
use flux_base::agent_registry;
use flux_base::i18n::{tr, trf};
use flux_base::notifications::Notification;
use flux_base::region_guard;
use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{App, AsyncApp, Context, Task, WeakEntity};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

impl CommitPanel {
    /// Whether the default enabled agent can write a commit message.
    pub(in crate::ui::commit::panel) fn can_generate(&self, cx: &App) -> bool {
        agent_registry::has_enabled_agent(cx)
            && self.claude.is_ready(cx)
            && self.claude.factory(cx).capabilities().one_shot_ask
    }

    /// "Write with `<Agent>`": the checked changes as they would be committed (partly checked files
    /// with their checked hunks, open documents with their unsaved text) and the repository's
    /// recent subjects go to the default agent's one-shot ask; the answer replaces the message,
    /// one undoable edit. A second click stops it.
    pub(in crate::ui::commit::panel) fn generate_message(&mut self, cx: &mut Context<Self>) {
        if self.generating.take().is_some() {
            if let Some(stop) = self.generating_stop.take() {
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            return cx.notify();
        }
        let factory = self.claude.factory(cx);
        let agent_id = factory.descriptor().id.to_string();
        let agent_name = factory.descriptor().name.clone();
        if !self.agent_allowed(&agent_id, &agent_name, cx) {
            return;
        }
        if !self.can_generate(cx) {
            let message = trf("{0} isn't ready", &[&agent_name]);
            return self.report(GitEvent::Message(message.into()), cx);
        }
        let agent_settings = flux_base::agent_registry::agent_settings(&agent_id, cx);
        let items = self.message_changes(cx);
        if items.is_empty() {
            return self.report(GitEvent::Message(tr("No changes are checked").into()), cx);
        }
        let Some(repo) = self.message_repo(cx) else {
            return;
        };
        let open = self.unsaved_texts(cx);
        let bases: Vec<Task<Option<Arc<str>>>> = items
            .iter()
            .map(|(change, _)| {
                if change.status == FileStatus::Untracked {
                    Task::ready(None)
                } else {
                    self.git
                        .update(cx, |git, cx| git.base_text(&change.path, cx))
                }
            })
            .collect();
        let stop = flux_base::region_guard::stop_flag_for(factory.descriptor().id.as_str(), cx);
        self.generating_stop = Some(stop.clone());
        self.generating_since = Some(Instant::now());
        self.generating = Some(cx.spawn(async move |this, cx| {
            let files = message_files(&this, items, bases, open, cx).await;
            let answer = cx
                .background_spawn(async move {
                    ask_commit_message(repo, files, factory, agent_settings, stop)
                })
                .await;
            this.update(cx, |this, cx| {
                this.message_written(answer, &agent_id, &agent_name, cx);
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// The country check blocks the agent: no commit message.
    pub(in crate::ui::commit::panel) fn message_refused(
        &mut self,
        agent_name: &str,
        refusal: &flux_base::region_guard::Refusal,
        cx: &mut Context<Self>,
    ) {
        let notification =
            Notification::error(trf("{0} couldn't write the commit message", &[&agent_name]))
                .body(refusal.message_for(agent_name))
                .action(tr("Check Again"), flux_base::region_guard::CheckCountry);
        self.git.update(cx, |git, cx| git.notify(notification, cx));
        cx.notify();
    }

    /// The country check: only where the policy allows this agent; an unfinished one starts the writing again when it
    /// has its answer.
    fn agent_allowed(&mut self, agent_id: &str, agent_name: &str, cx: &mut Context<Self>) -> bool {
        match flux_base::region_guard::gate_for(agent_id, true, cx) {
            flux_base::region_guard::Gate::Go => true,
            flux_base::region_guard::Gate::Wait => {
                let this = cx.weak_entity();
                let name = agent_name.to_string();
                flux_base::region_guard::wait_for(agent_id, cx, move |outcome, cx| {
                    this.update(cx, |this, cx| match outcome {
                        Ok(()) => this.generate_message(cx),
                        Err(refusal) => this.message_refused(&name, &refusal, cx),
                    })
                    .ok();
                });
                false
            }
            flux_base::region_guard::Gate::Refuse(refusal) => {
                self.message_refused(agent_name, &refusal, cx);
                false
            }
        }
    }

    /// The checked changes; `true` — partly checked.
    fn message_changes(&self, cx: &App) -> Vec<(Change, bool)> {
        let git = self.git.read(cx);
        self.changes
            .iter()
            .filter(|change| checkable(change))
            .map(|change| (change, git.check_state(change)))
            .filter(|(_, state)| *state != CheckState::Unchecked)
            .map(|(change, state)| (change.clone(), state == CheckState::Partial))
            .collect()
    }

    /// The commit saves open documents first: the message follows their unsaved text.
    fn unsaved_texts(&self, cx: &App) -> HashMap<PathBuf, String> {
        self.git
            .read(cx)
            .editors()
            .iter()
            .filter_map(|editor| {
                let document = editor.read(cx).document();
                let path = document.path().filter(|_| document.is_modified())?;
                Some((path.to_path_buf(), document.text().to_string()))
            })
            .collect()
    }

    /// The agent has answered (or failed).
    fn message_written(
        &mut self,
        answer: Result<String, flux_agent::AgentError>,
        agent_id: &str,
        agent_name: &str,
        cx: &mut Context<Self>,
    ) {
        self.generating = None;
        self.generating_stop = None;
        // Stopped by the country check: it tells why itself.
        if let Some(refusal) = region_guard::verdict_for(agent_id, cx).refusal()
            && matches!(answer, Err(flux_agent::AgentError::Stopped))
        {
            return self.message_refused(agent_name, &refusal, cx);
        }
        let failure = match answer.map(|text| clean_message(&text)) {
            Ok(message) if !message.is_empty() => {
                let message = self.with_template_prefix(message, cx);
                self.set_message(&message, cx);
                None
            }
            Ok(_) => Some(trf("{0}'s answer was empty", &[&agent_name])),
            Err(err) => Some(err.to_string()),
        };
        if let Some(failure) = failure {
            let notification =
                Notification::error(trf("{0} couldn't write the commit message", &[&agent_name]))
                    .body(failure);
            self.git.update(cx, |git, cx| git.notify(notification, cx));
        }
    }
}

/// The changes as they would be committed: a partly checked file with its checked hunks only.
async fn message_files(
    this: &WeakEntity<CommitPanel>,
    items: Vec<(Change, bool)>,
    bases: Vec<Task<Option<Arc<str>>>>,
    open: HashMap<PathBuf, String>,
    cx: &mut AsyncApp,
) -> Vec<MessageFile> {
    let mut files = Vec::new();
    for ((change, partial), base) in items.into_iter().zip(bases) {
        let base = base.await.map(|base| base.to_string()).unwrap_or_default();
        let current = match open.get(&change.path) {
            Some(text) => text.clone(),
            None => {
                let path = change.path.clone();
                cx.background_spawn(
                    async move { std::fs::read_to_string(&path).unwrap_or_default() },
                )
                .await
            }
        };
        let new = if partial {
            let path = change.path.clone();
            this.update(cx, |this, cx| {
                let git = this.git.read(cx);
                partial_content(&base, &current, |hunk| git.is_hunk_included(&path, hunk))
            })
            .unwrap_or(current)
        } else {
            current
        };
        files.push(MessageFile {
            relative: change.relative,
            status: change.status,
            old: base,
            new,
        });
    }
    files
}
