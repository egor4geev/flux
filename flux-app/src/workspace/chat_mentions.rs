use gpui::{App, Context, Entity, WeakEntity, Window};

use super::Workspace;
use crate::agents;
use crate::agents::chat::AgentChat;
use crate::agents::composer::EditorContext;
use crate::editor::Editor;

impl Workspace {
    // --- The editor and the chats ---

    /// What the chats mention along with a message: the file and the selected lines of the
    /// document last active in the editor (while a chat tab is active, the one before it).
    fn claude_editor_context(&self, cx: &App) -> Option<EditorContext> {
        let editor = self.claude_last_editor.as_ref()?.upgrade()?;
        if !self
            .tabs
            .iter()
            .any(|tab| tab.item.editor() == Some(&editor))
        {
            return None;
        }
        self.editor_context_of(&editor, cx)
    }

    fn editor_context_of(&self, editor: &Entity<Editor>, cx: &App) -> Option<EditorContext> {
        let editor = editor.read(cx);
        let path = editor.document().path()?;
        let relative = self
            .root
            .as_deref()
            .and_then(|root| path.strip_prefix(root).ok())
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned();
        let selection = editor.document().selection().primary();
        let (start, end) = (selection.from(), selection.to());
        let lines = (start != end).then(|| {
            let text = editor.document().text();
            let first = text.char_to_line(start) + 1;
            // A selection that ends at the start of a line doesn't take that line.
            let last = text.char_to_line(end.saturating_sub(1).max(start)) + 1;
            (first, last)
        });
        Some(EditorContext {
            path: relative,
            lines,
        })
    }

    /// The active tab changed or a document's selection moved: every chat's message field shows
    /// the file and lines it will mention (when sharing the selection is on).
    pub(super) fn update_claude_context(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = self.active_editor() {
            self.claude_last_editor = Some(editor.downgrade());
        }
        let context = crate::base::settings::claude(cx)
            .share_selection
            .then(|| self.claude_editor_context(cx))
            .flatten();
        for chat in self.claude_chats(cx) {
            let composer = chat.read(cx).composer().clone();
            let context = context.clone();
            composer.update(cx, |composer, cx| composer.set_editor_context(context, cx));
        }
    }

    /// ⌥⌘K: the active document's file and selected lines go into a chat's message as a mention
    /// (`@src/main.rs#L10-20`): the current chat, else the last one, else one in a tab; without
    /// any, a new session takes it once it starts.
    pub(super) fn add_selection_to_claude(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // From a chat's tab: the editor the user came from.
        let last = || self.claude_last_editor.as_ref()?.upgrade();
        let Some(editor) = self.active_editor().or_else(last) else {
            return;
        };
        let Some(context) = self.editor_context_of(&editor, cx) else {
            return;
        };
        let mention = format!("{} ", agents::mention(&context.path, context.lines));
        self.insert_into_chat(mention, window, cx);
    }

    /// Mentions (`@src/main.rs`, `@src/ui/`) go into the message of the current chat (else the
    /// last one, else one in a tab), which comes into sight; without any chat, a new session takes
    /// them once it starts. "Send to Claude" of the tree and the tabs, dropped files.
    pub(crate) fn send_mentions_to_claude(
        &mut self,
        mentions: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if mentions.is_empty() {
            return;
        }
        let text = mentions.join(" ") + " ";
        self.insert_into_chat(text, window, cx);
    }

    /// The chat that takes what comes from elsewhere in the window (a mention, a failed test): the
    /// current one, else the one last active, else any in the tabs.
    pub(super) fn receiving_chat(&self, window: &Window, cx: &App) -> Option<Entity<AgentChat>> {
        let last = self.claude_last_chat.as_ref().and_then(WeakEntity::upgrade);
        receiver(
            self.current_claude_chat(window, cx),
            last,
            self.claude_chats(cx),
        )
    }

    /// Text for a chat's message (mentions): the current chat, else the one last active, else any
    /// in the tabs, which comes forward; without any chat, a new session takes it once it starts
    /// (the console says why when `claude` isn't ready).
    fn insert_into_chat(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let chat = self.receiving_chat(window, cx);
        let Some(chat) = chat else {
            if self.claude.read(cx).is_ready(cx) {
                self.claude_pending_mention = Some(text);
            }
            return self.new_claude_session(window, cx);
        };
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.item.claude() == Some(&chat))
        {
            self.remember_claude_return();
            self.activate(index, window, cx);
        }
        chat.update(cx, |chat, cx| chat.insert(&text, window, cx));
    }

    /// Starts a new session with `agent_id` and puts the editor's selection (or file) mention into
    /// its prompt ("Run in <Agent>…").
    pub(crate) fn send_selection_to_agent(
        &mut self,
        agent_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let Some(context) = self.editor_context_of(&editor, cx) else {
            return;
        };
        let mention = format!("{} ", agents::mention(&context.path, context.lines));
        self.claude_pending_mention = Some(mention);
        self.new_agent_session(agent_id, window, cx);
    }

    /// A ready request (Explain, Fix…) in a new session: its chat comes into sight in a tab and the
    /// request goes at once; while `claude` isn't ready, the console says why.
    pub(crate) fn ask_claude(
        &mut self,
        input: flux_agent::UserInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<crate::agents::session::AgentSession>> {
        let session = self.claude.update(cx, |store, cx| store.new_session(cx));
        match &session {
            Some(session) => session.update(cx, |session, cx| session.send(input, cx)),
            None => self.show_console(window, cx),
        }
        session
    }
}

/// Of the chats `open` in the tabs: the current one, else the last active, else the first.
fn receiver<T: PartialEq>(current: Option<T>, last: Option<T>, open: Vec<T>) -> Option<T> {
    current
        .or_else(|| last.filter(|chat| open.contains(chat)))
        .or_else(|| open.into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_from_the_window_goes_to_the_chat_nearest_to_the_user() {
        assert_eq!(receiver(Some(3), Some(2), vec![1, 2, 3]), Some(3));
        assert_eq!(receiver(None, Some(2), vec![1, 2, 3]), Some(2));
        // The last one has been closed.
        assert_eq!(receiver(None, Some(4), vec![1, 2, 3]), Some(1));
        assert_eq!(receiver(None, Some(4), vec![]), None);
    }
}
