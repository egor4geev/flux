//! A message edited and sent again: the conversation goes on from just before it, in a new process.

use flux_agent::{EntryId, EntryKind, UserInput};
use gpui::{AppContext, Context, Task};

use crate::api::SessionEvent;
use crate::model::session::{AgentSession, EditPoint, Restart};
use crate::services::session::find_edit_point;
use flux_base::i18n::tr;

impl AgentSession {
    /// Where the message `id` can be edited from (its parent in the saved conversation).
    pub fn edit_point(
        &self,
        id: EntryId,
        cx: &mut Context<Self>,
    ) -> Task<Result<EditPoint, String>> {
        if !self.factory.capabilities().edit_and_resend {
            return Task::ready(Err(
                tr("Editing messages isn't supported by this agent").to_string()
            ));
        }
        let uuid = self
            .model
            .entries
            .iter()
            .find_map(|entry| match &entry.kind {
                EntryKind::User(user) if entry.id == id => Some(user.uuid.clone()),
                _ => None,
            });
        let Some(uuid) = uuid else {
            return Task::ready(Err(tr("The message isn't in the conversation").to_string()));
        };
        let Some(session_id) = self.model.info.session_id.clone() else {
            return Task::ready(Ok(EditPoint {
                from: id,
                resume_at: None,
            }));
        };
        let missing = tr("The session's record doesn't have this message").to_string();
        let Some(uuid) = uuid else {
            return Task::ready(Err(missing));
        };
        let factory = self.factory.clone();
        let settings = self.options.settings.clone();
        let cwd = self.options.cwd.clone();
        cx.background_spawn(async move {
            find_edit_point(factory, settings, cwd, session_id, uuid, id, missing)
        })
    }

    /// Sends an edited message: drops entries from `point.from` onward and restarts the backend
    /// cut at `point.resume_at`.
    pub fn send_edited(&mut self, point: EditPoint, input: UserInput, cx: &mut Context<Self>) {
        if self.is_flow() || self.launch_status().is_some() {
            return;
        }
        self.held.retain(|id| *id < point.from);
        let dropped: Vec<EntryId> = self
            .shells
            .keys()
            .filter(|id| **id >= point.from)
            .copied()
            .collect();
        for id in dropped {
            if let Some(run) = self.shells.remove(&id)
                && let Some(process) = &run.process
            {
                process.stop();
            }
        }
        let unsent = self.drop_held();
        if !unsent.is_empty() {
            cx.emit(SessionEvent::Unsent(unsent));
        }
        let working = self.model.is_working();
        let changes = self.model.truncate_from(point.from);
        self.emit(changes, cx);
        self.restart = Some(Restart {
            resume_at: point.resume_at,
            input: Some(input),
        });
        let Some(conn) = &self.connection else {
            if self.stopping.killing {
                // The old process is on its way out: its end starts the new one.
                return;
            }
            return self.restart_now(cx);
        };
        if working {
            let _ = conn.interrupt();
        }
        conn.close();
    }

    pub(in crate::model::session) fn restart_now(&mut self, cx: &mut Context<Self>) {
        let Some(restart) = self.restart.take() else {
            return;
        };
        let resume_id = restart
            .resume_at
            .as_ref()
            .and_then(|_| self.model.info.session_id.clone());
        self.options.resume = resume_id.is_some();
        self.options.session_id = resume_id.or_else(|| self.factory.new_session_id());
        self.options.resume_at = restart.resume_at;
        self.start(cx);
        self.options.resume_at = None;
        self.send_with_held(restart.input, cx);
    }
}
