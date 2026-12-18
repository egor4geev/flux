use serde_json::{Value, json};

use crate::services::mcp_bridge::McpServerEntry;

impl McpServerEntry {
    /// ACP representation for session/new, session/load and session/resume.
    pub fn to_json(&self) -> Value {
        let env: Vec<Value> = self
            .env
            .iter()
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect();
        json!({
            "name": self.name,
            "command": self.command,
            "args": self.args,
            "env": env,
        })
    }
}
