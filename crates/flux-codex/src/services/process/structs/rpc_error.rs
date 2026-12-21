use serde_json::Value;

/// A JSON-RPC error object returned by `codex app-server`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}
