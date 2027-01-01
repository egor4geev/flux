use crate::services::process::RpcError;

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (code {})", self.message, self.code)
    }
}

impl std::error::Error for RpcError {}

impl RpcError {
    pub fn is_auth_required(&self) -> bool {
        self.code == -32000
            && self
                .message
                .to_ascii_lowercase()
                .contains("authentication required")
    }

    /// ACP's «resource not found»: there is no such session.
    pub fn is_not_found(&self) -> bool {
        self.code == -32002
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rpc_error_detects_auth_required() {
        let err = RpcError {
            code: -32000,
            message: "Authentication required".into(),
            data: None,
        };
        assert!(err.is_auth_required());
        let other = RpcError {
            code: -32602,
            message: "Unknown model ID".into(),
            data: None,
        };
        assert!(!other.is_auth_required() && !other.is_not_found());
        let gone = RpcError {
            code: -32002,
            message: "Session not found: abc".into(),
            data: None,
        };
        assert!(gone.is_not_found());
    }
}
