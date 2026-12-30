use crate::services::process::RpcError;

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (code {})", self.message, self.code)
    }
}

impl std::error::Error for RpcError {}

impl RpcError {
    pub fn is_auth_required(&self) -> bool {
        let lower = self.message.to_ascii_lowercase();
        lower.contains("authentication required")
            || lower.contains("not logged in")
            || lower.contains("unauthorized")
    }

    /// Codex has no such thread; one it has and can't read is told otherwise.
    pub fn is_missing_thread(&self) -> bool {
        self.message.starts_with("thread not loaded: ")
            || self.message.starts_with("no rollout found for thread id ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rpc_error_detects_auth_required() {
        let err = RpcError {
            code: -32600,
            message: "codex account authentication required to read rate limits".into(),
            data: None,
        };
        assert!(err.is_auth_required());
        let other = RpcError {
            code: -32600,
            message: "thread not loaded: abc".into(),
            data: None,
        };
        assert!(!other.is_auth_required());
        assert!(other.is_missing_thread() && !err.is_missing_thread());
    }
}
