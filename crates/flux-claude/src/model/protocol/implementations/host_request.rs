use serde_json::{Value, json};

use crate::model::protocol::HostRequest;
use crate::types::Effort;

impl HostRequest {
    /// The `request` object of the control request.
    pub fn to_json(&self) -> Value {
        match self {
            HostRequest::Initialize(fields) => {
                let mut request = json!({ "subtype": "initialize" });
                if let (Some(request), Some(fields)) = (request.as_object_mut(), fields.as_object())
                {
                    for (key, value) in fields {
                        request.insert(key.clone(), value.clone());
                    }
                }
                request
            }
            HostRequest::Interrupt => json!({ "subtype": "interrupt" }),
            HostRequest::SetPermissionMode(mode) => {
                json!({ "subtype": "set_permission_mode", "mode": mode.wire() })
            }
            HostRequest::SetModel(model) => json!({ "subtype": "set_model", "model": model }),
            HostRequest::SetEffort(effort) => json!({
                "subtype": "apply_flag_settings",
                "settings": { "effortLevel": effort.map(Effort::wire) },
            }),
            HostRequest::ListModels => json!({ "subtype": "list_models" }),
            HostRequest::GetUsage => json!({ "subtype": "get_usage", "skip_behaviors": true }),
            HostRequest::GetContextUsage => {
                json!({ "subtype": "get_context_usage", "detail": "summary" })
            }
            HostRequest::GetBinaryVersion => json!({ "subtype": "get_binary_version" }),
            HostRequest::FileSuggestions(query) => {
                json!({ "subtype": "file_suggestions", "query": query })
            }
            HostRequest::RenameSession(title) => {
                json!({ "subtype": "rename_session", "title": title, "source": "host" })
            }
            HostRequest::CancelQueued(uuid) => {
                json!({ "subtype": "cancel_async_message", "message_uuid": uuid })
            }
            HostRequest::StopTask(task_id) => json!({ "subtype": "stop_task", "task_id": task_id }),
        }
    }
}
