//! What is typed comes back when the chat is opened again, and after a restart.

use std::time::Duration;

use gpui::{App, Context, Entity};

use crate::history::now_seconds;
use crate::model::drafts::{Draft, DraftKey, HeldDrafts};
use crate::services::drafts;
use crate::session::AgentSession;
use crate::ui::composer::{Composer, DraftKeeper};

/// The draft is written this long after the last key.
const WRITE_AFTER: Duration = Duration::from_millis(400);

impl DraftKeeper {
    /// The keeper of the session's field and the text to go on with. None for an automation's
    /// session: nobody writes there.
    pub(in crate::ui::composer) fn of(
        session: &Entity<AgentSession>,
        cx: &mut App,
    ) -> Option<(Self, Option<String>)> {
        let (root, chat) = {
            let session = session.read(cx);
            if session.is_flow() || session.is_private() {
                return None;
            }
            let root = session.model().info.cwd.to_string_lossy().into_owned();
            (root, chat_id(session))
        };
        let book = drafts::load();
        let held = cx.default_global::<HeldDrafts>();
        let draft = match &chat {
            Some(id) => book.chat(id),
            None => book.left(&root, |id| held.holds(id)),
        };
        let kept = draft.map(|draft| (draft.key.clone(), draft.text.clone()));
        let id = match &kept {
            Some((DraftKey::New(id), _)) => {
                held.hold(id);
                Some(id.clone())
            }
            _ => None,
        };
        let text = kept.as_ref().map(|(_, text)| text.clone());
        let keeper = Self {
            root,
            kept,
            id,
            write: None,
        };
        Some((keeper, text))
    }
}

/// The session a draft belongs to; `None` before the first message.
fn chat_id(session: &AgentSession) -> Option<String> {
    let started = !session.is_draft();
    started.then(|| session.cli_id().map(str::to_string))?
}

impl Composer {
    /// The text changed: it is kept in a moment, an emptied field (the message went) — at once.
    pub(in crate::ui::composer) fn keep_draft_soon(&mut self, cx: &mut Context<Self>) {
        let empty = self.draft_text(cx).trim().is_empty();
        let Some(keeper) = &mut self.draft else {
            return;
        };
        if empty {
            return self.keep_draft(cx);
        }
        keeper.write = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(WRITE_AFTER).await;
            this.update(cx, |this, cx| this.keep_draft(cx)).ok();
        }));
    }

    /// Writes the draft if the file has another one.
    fn keep_draft(&mut self, cx: &mut App) {
        let text = self.draft_text(cx);
        let chat = chat_id(self.session.read(cx));
        let Some(keeper) = &mut self.draft else {
            return;
        };
        keeper.write = None;
        let draft = (!text.trim().is_empty()).then(|| {
            let key = match chat {
                Some(id) => DraftKey::Chat(id),
                None => {
                    let make = || cx.default_global::<HeldDrafts>().make();
                    DraftKey::New(keeper.id.get_or_insert_with(make).clone())
                }
            };
            (key, text)
        });
        if draft == keeper.kept {
            return;
        }
        let before = std::mem::replace(&mut keeper.kept, draft.clone());
        drafts::change(|book| {
            if let Some((key, _)) = before {
                book.forget(&key);
            }
            if let Some((key, text)) = draft {
                let at = now_seconds();
                book.keep(&keeper.root, Draft { key, text, at });
            }
        });
    }

    /// The chat closes: what is typed is kept, and another new chat may take it up.
    pub(in crate::ui::composer) fn leave_draft(&mut self, cx: &mut App) {
        self.keep_draft(cx);
        if let Some(id) = self.draft.take().and_then(|keeper| keeper.id) {
            cx.default_global::<HeldDrafts>().let_go(&id);
        }
    }

    /// The message being written: while a sent one is edited, the one that waits for it.
    fn draft_text(&self, cx: &App) -> String {
        match &self.editing {
            Some(editing) => editing.draft.clone(),
            None if self.shell_mode => format!("!{}", self.input.read(cx).text()),
            None => self.input.read(cx).text(),
        }
    }
}
