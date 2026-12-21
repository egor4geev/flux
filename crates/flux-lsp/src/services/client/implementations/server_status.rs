use serde_json::Value;

use crate::api::Health;
use crate::services::client::ServerStatus;

impl ServerStatus {
    pub(in crate::services::client) fn from_params(params: &Value) -> Option<Self> {
        let health = match params.get("health")?.as_str()? {
            "ok" => Health::Ok,
            "warning" => Health::Warning,
            "error" => Health::Error,
            _ => return None,
        };
        Some(Self {
            health,
            quiescent: params
                .get("quiescent")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            message: params
                .get("message")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|message| !message.is_empty())
                .map(str::to_owned),
        })
    }
}
