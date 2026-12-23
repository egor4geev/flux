//! While the agent waits, the message field answers it: what a message does then, and what the
//! empty field says about it.

use flux_agent::Status;
use gpui::{App, Context, EventEmitter, SharedString, Window};

use crate::api::ComposerEvent;
use crate::model::cards::{Reply, ReplyKind};
use crate::ui::composer::Composer;
use flux_base::i18n::{tr, trf};
use flux_base::settings;

impl EventEmitter<ComposerEvent> for Composer {}

impl Composer {
    /// A `!` command runs in the project; ⌘↵ (`SendNow`) runs it the other way than Settings →
    /// Claude Code says.
    pub(in crate::ui::composer) fn run_command(
        &mut self,
        command: &str,
        now: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if command.is_empty() {
            return;
        }
        let answer = settings::claude(cx).answer_commands != now;
        let command = command.to_string();
        self.session
            .update(cx, |session, cx| session.run_shell(command, answer, cx));
        self.shell_mode = false;
        self.input.update(cx, |input, cx| input.set_text("", cx));
        self.was_empty = true;
        self.focus(window, cx);
        cx.notify();
    }

    /// What a message answers from now on; `None` — the agent waits for nothing.
    pub fn set_reply(&mut self, reply: Option<Reply>, cx: &mut Context<Self>) {
        if self.reply != reply {
            self.reply = reply;
            cx.notify();
        }
    }

    /// While the agent waits, a message is the answer, and ⌘↵ in the empty field takes the
    /// recommended one. A slash command, an edited message and one with pictures or a plugin's
    /// text go as usual. Whether the chat took it.
    pub(in crate::ui::composer) fn send_reply(
        &mut self,
        body: &str,
        now: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(reply) = &self.reply else {
            return false;
        };
        let plain = self.images.is_empty() && self.attachments.is_empty() && self.editing.is_none();
        if !plain || body.starts_with('/') {
            return false;
        }
        if body.is_empty() {
            if now {
                cx.emit(ComposerEvent::TakeRecommended);
            }
            return now;
        }
        cx.emit(ComposerEvent::Reply {
            id: reply.id.clone(),
            text: body.to_string(),
        });
        self.input.update(cx, |input, cx| input.set_text("", cx));
        self.was_empty = true;
        self.close_suggestions(cx);
        cx.notify();
        true
    }

    /// What the empty field says: why it waits, what a message will do.
    pub(in crate::ui::composer) fn placeholder(
        &self,
        agent: &str,
        blocked: bool,
        cx: &App,
    ) -> SharedString {
        let model = self.session.read(cx).model();
        if blocked && !self.shell_mode {
            return trf("The text stays here until {0} is unblocked", &[&agent]).into();
        }
        if let Some(agent) = &self.agent {
            return match agent.waits {
                true => tr("Delivered when the agent is done").into(),
                false => tr("A message for the agent").into(),
            };
        }
        if self.shell_mode {
            return tr("A command, e.g. git status").into();
        }
        match self.reply.as_ref().map(|reply| reply.kind) {
            Some(ReplyKind::Permission) => {
                return trf("Answer {0} above, or say what to do instead", &[&agent]).into();
            }
            Some(ReplyKind::Plan) => {
                return tr("Approve the plan above, or say what to change").into();
            }
            Some(ReplyKind::Question) => {
                return tr("Choose an answer above, or write your own").into();
            }
            None => {}
        }
        if !model.pending.is_empty() {
            trf("Answer {0} above, or write here", &[&agent]).into()
        } else if model.is_working() {
            trf("{0} is working — your message will wait", &[&agent]).into()
        } else if matches!(model.status, Status::Exited { .. }) {
            trf("{0} stopped — a message resumes the session", &[&agent]).into()
        } else if settings::agents(cx).shell_commands {
            trf(
                "Write to {0}… (@ — file, / — commands, ! — shell command)",
                &[&agent],
            )
            .into()
        } else {
            trf("Write to {0}… (@ — file, / — commands)", &[&agent]).into()
        }
    }
}
