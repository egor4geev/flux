//! The interfaces the window answers: notifications, dialogs, documents, the status bar, views.

use crate::api::bindings::flux::plugin::{dialogs, editors, notifications, status_bar, ui};
use crate::api::types::{EditorInfo, Range};
use crate::runtime::{EditorCall, EditorReply, HostCall, State, WindowCall, WindowReply};
use crate::services::host::instance_state::no_answer;

impl notifications::Host for State {
    fn notify(&mut self, notification: notifications::Notification) -> u64 {
        let id = self.host.next_id();
        let notification = self.host.checked(notification);
        self.host.call(HostCall::Notify { id, notification });
        id
    }

    fn update(&mut self, id: u64, notification: notifications::Notification) {
        let notification = self.host.checked(notification);
        self.host
            .call(HostCall::UpdateNotification { id, notification });
    }

    fn set_progress(&mut self, id: u64, value: Option<notifications::Progress>) {
        self.host.call(HostCall::SetProgress {
            id,
            progress: value,
        });
    }

    fn expire(&mut self, id: u64) {
        self.host.call(HostCall::ExpireNotification { id });
    }

    fn remove(&mut self, id: u64) {
        self.host.call(HostCall::RemoveNotification { id });
    }
}

impl dialogs::Host for State {
    fn ask(&mut self, question: dialogs::Question) -> u64 {
        let id = self.host.next_id();
        self.host.call(HostCall::Ask { id, question });
        id
    }

    fn ask_text(&mut self, question: dialogs::TextQuestion) -> u64 {
        let id = self.host.next_id();
        self.host.call(HostCall::AskText { id, question });
        id
    }

    fn ask_form(&mut self, form: dialogs::Form) -> u64 {
        let id = self.host.next_id();
        self.host.call(HostCall::AskForm { id, form });
        id
    }

    fn pick_files(&mut self, options: dialogs::FilePick) -> u64 {
        let id = self.host.next_id();
        self.host.call(HostCall::PickFiles { id, options });
        id
    }
}

impl editors::Host for State {
    fn active(&mut self) -> Option<EditorInfo> {
        match self.host.editor(EditorCall::Active) {
            Some(EditorReply::Editor(info)) => info,
            _ => None,
        }
    }

    fn list(&mut self) -> Vec<EditorInfo> {
        match self.host.editor(EditorCall::List) {
            Some(EditorReply::Editors(editors)) => editors,
            _ => Vec::new(),
        }
    }

    fn text(&mut self, editor: u64) -> Option<String> {
        match self.host.editor(EditorCall::Text(editor)) {
            Some(EditorReply::Text(text)) => text,
            _ => None,
        }
    }

    fn selections(&mut self, editor: u64) -> Vec<Range> {
        match self.host.editor(EditorCall::Selections(editor)) {
            Some(EditorReply::Selections(selections)) => selections,
            _ => Vec::new(),
        }
    }

    fn set_selections(&mut self, editor: u64, selections: Vec<Range>) -> Result<(), String> {
        self.host
            .done(EditorCall::SetSelections(editor, selections))
    }

    fn edit(&mut self, editor: u64, edits: Vec<editors::TextEdit>) -> Result<(), String> {
        self.host.done(EditorCall::Edit(editor, edits))
    }

    fn open(&mut self, path: String, selection: Option<Range>) -> Result<u64, String> {
        match self.host.editor(EditorCall::Open(path, selection)) {
            Some(EditorReply::Opened(result)) => result,
            _ => Err(no_answer()),
        }
    }

    fn save(&mut self, editor: u64) -> Result<(), String> {
        self.host.done(EditorCall::Save(editor))
    }

    fn close(&mut self, editor: u64) -> Result<(), String> {
        match self.host.window(WindowCall::CloseEditor(editor)) {
            Some(WindowReply::Done(result)) => result,
            _ => Err(no_answer()),
        }
    }
}

impl status_bar::Host for State {
    fn set(&mut self, id: String, item: Option<status_bar::StatusItem>) {
        let manifest = &self.host.entry.manifest;
        if !manifest.status_items.iter().any(|known| known.id == id) {
            self.host.warn(&format!(
                "status-bar.set: the item \"{id}\" isn't in flux-plugin.toml"
            ));
            return;
        }
        let item = item.map(|mut item| {
            if let Some(command) = &item.command
                && !self.host.known_command(command, "a status bar item")
            {
                item.command = None;
            }
            item
        });
        self.host.call(HostCall::SetStatusItem { id, item });
    }
}

impl ui::Host for State {
    fn set_view(&mut self, window: String, view: ui::View) {
        if self.host.known_window(&window, "ui.set-view") {
            self.host.call(HostCall::SetView {
                window,
                view,
                styles: Vec::new(),
            });
        }
    }

    fn set_styled_view(&mut self, window: String, view: ui::View, styles: Vec<ui::Style>) {
        if self.host.known_window(&window, "ui.set-styled-view") {
            self.host.call(HostCall::SetView {
                window,
                view,
                styles,
            });
        }
    }

    fn show(&mut self, window: String) {
        if self.host.known_window(&window, "ui.show") {
            self.host.call(HostCall::ShowToolWindow { window });
        }
    }

    fn hide(&mut self, window: String) {
        if self.host.known_window(&window, "ui.hide") {
            self.host.call(HostCall::HideToolWindow { window });
        }
    }

    fn set_title(&mut self, window: String, title: String) {
        if self.host.known_window(&window, "ui.set-title") {
            self.host
                .call(HostCall::SetToolWindowTitle { window, title });
        }
    }

    fn update_conversation(
        &mut self,
        window: String,
        element: String,
        changes: Vec<ui::ConversationChange>,
    ) {
        if self.host.known_window(&window, "ui.update-conversation") && !changes.is_empty() {
            self.host.call(HostCall::UpdateConversation {
                window,
                element,
                changes,
            });
        }
    }

    fn open_tab(&mut self, window: String, key: String, title: String, focus: bool) -> String {
        let tab = format!("{window}/{key}");
        let tabbed = self
            .host
            .entry
            .manifest
            .tool_window(&window)
            .is_some_and(|spec| spec.tabs);
        if !tabbed {
            self.host.warn(&format!(
                "ui.open-tab: \"{window}\" isn't a tool window with tabs = true in flux-plugin.toml"
            ));
        } else if key.is_empty() {
            self.host.warn("ui.open-tab: the key is empty");
        } else {
            self.host.call(HostCall::OpenTab {
                window,
                key,
                title,
                focus,
            });
        }
        tab
    }

    fn set_badge(&mut self, window: String, badge: Option<String>) {
        if self.host.known_window(&window, "ui.set-badge") {
            self.host.call(HostCall::SetBadge { window, badge });
        }
    }

    fn set_restorable(&mut self, window: String, restorable: bool) {
        if self.host.known_window(&window, "ui.set-restorable") {
            self.host
                .call(HostCall::SetRestorable { window, restorable });
        }
    }

    fn focus(&mut self, window: String, element: String) {
        if self.host.known_window(&window, "ui.focus") {
            self.host.call(HostCall::FocusElement { window, element });
        }
    }

    fn conversation_transcript(
        &mut self,
        window: String,
        element: String,
        items: Vec<ui::MessageTranscript>,
    ) {
        if self
            .host
            .known_window(&window, "ui.conversation-transcript")
            && !items.is_empty()
        {
            self.host.call(HostCall::ConversationTranscript {
                window,
                element,
                items,
            });
        }
    }

    fn conversation_transcript_clear(
        &mut self,
        window: String,
        element: String,
        messages: Vec<String>,
    ) {
        if self
            .host
            .known_window(&window, "ui.conversation-transcript-clear")
            && !messages.is_empty()
        {
            self.host.call(HostCall::ConversationTranscriptClear {
                window,
                element,
                messages,
            });
        }
    }
}
