use serde_json::{Value, json};

use crate::services::client::{Reply, abbreviate};
use crate::services::transport;

impl Reply {
    pub(in crate::services::client) fn send(&self, applied: bool, failure: Option<String>) {
        let Some(writer) = self.writer.lock().unwrap_or_else(|e| e.into_inner()).take() else {
            return;
        };
        let mut result = json!({ "applied": applied });
        if let Some(reason) = failure {
            result["failureReason"] = Value::String(reason);
        }
        let body =
            serde_json::to_vec(&json!({ "jsonrpc": "2.0", "id": self.id, "result": result }))
                .expect("JSON values serialize");
        if self.log {
            eprintln!("[lsp {}] --> {}", self.name, abbreviate(&body));
        }
        let _ = writer.send(transport::frame(&body));
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        self.send(false, Some("Flux did not apply the edit".to_string()));
    }
}
