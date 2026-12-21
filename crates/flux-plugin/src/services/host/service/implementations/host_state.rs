use crate::api::events::Event;
use crate::runtime::{HostCall, WindowCall};
use crate::services::host::HostState;
use crate::services::host::service::{NO_WINDOW, editor_reply, window_call_name, window_reply};

impl HostState {
    /// A call of the service (it has no window): the ones the app carries out for the whole app
    /// go on; a question is answered as dismissed at once, a call that waits for the window gets
    /// an empty answer or [`NO_WINDOW`]; the rest is dropped. Each but the first kind leaves a
    /// line in the log.
    pub(in crate::services::host) fn service_call(&self, call: HostCall) -> Option<HostCall> {
        let what = match &call {
            HostCall::Notify { .. }
            | HostCall::UpdateNotification { .. }
            | HostCall::SetProgress { .. }
            | HostCall::ExpireNotification { .. }
            | HostCall::RemoveNotification { .. }
            | HostCall::SetSetting { .. }
            | HostCall::SetSettingStatus { .. }
            | HostCall::HelperProgress { .. }
            | HostCall::Claude { .. }
            | HostCall::Agents { .. }
            | HostCall::Automation { .. }
            | HostCall::ToolRespond { .. }
            | HostCall::ToolConfirm { .. }
            | HostCall::ProjectWindow { .. }
            | HostCall::Window {
                call: WindowCall::OpenUrl(_) | WindowCall::CopyText(_) | WindowCall::OpenFile { .. },
                ..
            } => return Some(call),
            HostCall::Ask { id, .. } => {
                self.events.send(Event::DialogAnswered((*id, None)));
                "dialogs.ask"
            }
            HostCall::AskText { id, .. } => {
                self.events.send(Event::TextAnswered((*id, None)));
                "dialogs.ask-text"
            }
            HostCall::AskForm { id, .. } => {
                self.events.send(Event::FormAnswered((*id, None)));
                "dialogs.ask-form"
            }
            HostCall::PickFiles { id, .. } => {
                self.events.send(Event::FilesPicked((*id, None)));
                "dialogs.pick-files"
            }
            HostCall::OpenPicker { id, .. } => {
                self.events.send(Event::PickerChosen((*id, None)));
                "picker.open"
            }
            HostCall::UpdatePicker { .. } | HostCall::ClosePicker { .. } => "picker",
            HostCall::SetCommandEnabled { .. } => "commands.set-enabled",
            HostCall::SetStatusItem { .. } => "status-bar.set",
            HostCall::SetView { .. }
            | HostCall::ShowToolWindow { .. }
            | HostCall::HideToolWindow { .. }
            | HostCall::SetToolWindowTitle { .. }
            | HostCall::UpdateConversation { .. }
            | HostCall::ConversationTranscript { .. }
            | HostCall::ConversationTranscriptClear { .. }
            | HostCall::OpenTab { .. }
            | HostCall::SetBadge { .. }
            | HostCall::SetRestorable { .. }
            | HostCall::FocusElement { .. } => "ui",
            HostCall::Editor { call, reply } => {
                let _ = reply.send(editor_reply(call));
                "editors"
            }
            HostCall::Window { call, reply } => {
                match window_reply(call) {
                    Some(answer) => {
                        let _ = reply.send(answer);
                    }
                    None => {
                        if let WindowCall::GitNewBranch { id, .. }
                        | WindowCall::GitCheckout { id, .. } = call
                        {
                            self.events
                                .send(Event::GitDone((*id, Err(NO_WINDOW.to_string()))));
                        }
                    }
                }
                window_call_name(call)
            }
        };
        self.warn(&format!(
            "{what}: not in the plugin's service — it has no window"
        ));
        None
    }
}
