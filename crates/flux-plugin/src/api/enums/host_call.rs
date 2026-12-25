//! The plugin's calls the window carries out.

use std::sync::mpsc::Sender;

use serde_json::Value;

use crate::api::dialogs::{FilePick, Form, Question, TextQuestion};
use crate::api::notifications::{Notification, Progress};
use crate::api::picker::{PickerItem, PickerSpec};
use crate::api::settings::SettingStatus;
use crate::api::status_bar::StatusItem;
use crate::api::tools::{Confirmation, ToolImage, ToolOutput};
use crate::api::ui::{ConversationChange, MessageTranscript, Style, View};
use crate::api::{EditorCall, EditorReply, WindowCall, WindowReply};

/// The plugin's calls the window carries out. Ids of notifications and questions are the
/// plugin's own (the instance numbers them); the window maps them to its notifications.
#[derive(Debug)]
pub enum HostCall {
    Notify {
        id: u64,
        notification: Notification,
    },
    UpdateNotification {
        id: u64,
        notification: Notification,
    },
    SetProgress {
        id: u64,
        progress: Option<Progress>,
    },
    ExpireNotification {
        id: u64,
    },
    RemoveNotification {
        id: u64,
    },
    /// A question; the answer goes back as `Event::DialogAnswered(id, …)`.
    Ask {
        id: u64,
        question: Question,
    },
    /// A question with a text field; the answer goes back as `Event::TextAnswered(id, …)`.
    AskText {
        id: u64,
        question: TextQuestion,
    },
    /// A dialog with fields (`dialogs.ask-form`); the answer goes back as
    /// `Event::FormAnswered(id, …)`.
    AskForm {
        id: u64,
        form: Form,
    },
    /// `picker.open`: a popup list; the choice goes back as `Event::PickerChosen(id, …)`, the
    /// query of a live one as `Event::PickerQuery(id, …)`. Opening one closes the plugin's
    /// previous picker (with `PickerChosen(previous, None)`).
    OpenPicker {
        id: u64,
        spec: PickerSpec,
    },
    /// `picker.update`: new items of an open picker.
    UpdatePicker {
        id: u64,
        items: Vec<PickerItem>,
        loading: bool,
    },
    /// `picker.close`: closes it without a choice.
    ClosePicker {
        id: u64,
    },
    /// `settings.set`: the value (checked against the manifest already) for `settings.json`;
    /// none — back to the default. The window doesn't tell the plugin `settings-changed` back.
    SetSetting {
        key: String,
        value: Option<Value>,
    },
    /// `settings.set-status`: a `status` line of the plugin's settings page; none — the manifest's
    /// text.
    SetSettingStatus {
        key: String,
        status: Option<SettingStatus>,
    },
    SetCommandEnabled {
        command: String,
        enabled: bool,
    },
    SetStatusItem {
        id: String,
        item: Option<StatusItem>,
    },
    /// `ui.set-view` and `ui.set-styled-view` (API 0.12): the content of a window; `styles` — the
    /// looks of its elements by their index, none for a plain view.
    SetView {
        window: String,
        view: View,
        styles: Vec<Style>,
    },
    ShowToolWindow {
        window: String,
    },
    HideToolWindow {
        window: String,
    },
    /// `ui.set-title` (API 0.3): the window's title in its header or tab; empty — the manifest's.
    SetToolWindowTitle {
        window: String,
        title: String,
    },
    /// `ui.update-conversation` (API 0.5): changes of a `conversation` element, in order.
    UpdateConversation {
        window: String,
        element: String,
        changes: Vec<ConversationChange>,
    },
    /// `ui.conversation-transcript` (API 0.10): sets/updates transcript overlays on messages.
    ConversationTranscript {
        window: String,
        element: String,
        items: Vec<MessageTranscript>,
    },
    /// `ui.conversation-transcript-clear` (API 0.10): clears transcript overlays on messages.
    ConversationTranscriptClear {
        window: String,
        element: String,
        messages: Vec<String>,
    },
    /// `ui.open-tab` (API 0.5): opens the tab `<window>/<key>` (checked: a window with tabs) or
    /// brings it forward.
    OpenTab {
        window: String,
        key: String,
        title: String,
        focus: bool,
    },
    /// `ui.set-badge` (API 0.5): the launchpad icon's count, the tab's dot; none — no mark.
    SetBadge {
        window: String,
        badge: Option<String>,
    },
    /// `ui.set-restorable` (API 0.5): whether the tab `<window>/<key>` comes back with the project
    /// and is kept in a context.
    SetRestorable {
        window: String,
        restorable: bool,
    },
    /// `ui.focus` (API 0.5): the keyboard to a text field of the window's view.
    FocusElement {
        window: String,
        element: String,
    },
    /// `dialogs.pick-files` (API 0.5): the system's file dialog; the paths go back as
    /// `Event::FilesPicked(id, …)`.
    PickFiles {
        id: u64,
        options: FilePick,
    },
    /// `tools.respond` (API 0.5) and `tools.respond-with-images` (API 0.10): the answer to a
    /// call of one of the plugin's tools (the window drops one to a call that is gone).
    ToolRespond {
        call: u64,
        output: ToolOutput,
        images: Vec<ToolImage>,
    },
    /// `tools.confirm` (API 0.5): the card of a `write` tool's call in Claude's chat; the choice
    /// goes back as `Event::ToolConfirmed(call, …)`.
    ToolConfirm {
        call: u64,
        card: Box<Confirmation>,
    },
    /// `process.helper` (API 0.5) has been downloading the plugin's program `helper` for over a
    /// second: (bytes so far, all bytes — 0 when unknown); none — the download ended. The window
    /// shows it.
    HelperProgress {
        helper: String,
        progress: Option<(u64, u64)>,
    },
    /// A call about documents: the plugin's thread waits for the reply.
    Editor {
        call: EditorCall,
        reply: Sender<EditorReply>,
    },
    /// A call of the interfaces the window does the work of (terminals, proposals, Git, problems,
    /// the browser, the clipboard, closing a tab). The plugin's thread waits for the reply to the
    /// calls that return something; the others drop the receiver, and the window's reply goes
    /// nowhere.
    Window {
        call: WindowCall,
        reply: Sender<WindowReply>,
    },
    /// A call of `agent-remote` / `claude-remote` (API 0.6+; the permission checked): the app
    /// carries it out for the whole app ([`crate::claude_remote`]) — from a window's instance and
    /// from the service alike. The plugin's thread waits for the reply.
    Claude {
        call: crate::claude_remote::RemoteCall,
        reply: Sender<crate::claude_remote::RemoteReply>,
    },
    /// A call of `agents` (API 0.7; no special permission): default agent, list of agents, open
    /// Settings → Agents. Available in window instances and services alike.
    Agents {
        call: crate::claude_remote::AgentsCall,
        reply: Sender<crate::claude_remote::AgentsReply>,
    },
    /// `tasks.run` (API 0.6; the permission checked): the window of a project (its folder) —
    /// opened in the background when none has it — once it is ready for a task's action (its
    /// repositories found, Claude's check done). The reply is the window's id among the plugins'
    /// instances ([`InstanceRole::Window`]), or why there is none: a plain sentence. From a
    /// window's instance and from the service alike; the plugin's thread waits.
    ///
    /// [`InstanceRole::Window`]: crate::api::InstanceRole::Window
    ProjectWindow {
        project: String,
        reply: Sender<Result<u64, String>>,
    },
    /// A call of `automation` (API 0.8): trigger emit, subscriptions, and remote automation
    /// control (`automations` permission). All mutating calls leave `reply` as `None` (post-only).
    Automation {
        call: crate::automation::AutomationCall,
        reply: Option<Sender<crate::automation::AutomationReply>>,
    },
}
