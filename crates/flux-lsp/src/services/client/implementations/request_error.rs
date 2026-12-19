use std::fmt;

use serde_json::Value;

use crate::services::client::RequestError;

impl RequestError {
    /// `ContentModified` (-32801) and `RequestCancelled` (-32800): the answer is outdated rather
    /// than wrong; ask again after the next edit, don't report it.
    pub fn is_outdated(&self) -> bool {
        matches!(
            self,
            Self::Server {
                code: -32801 | -32800,
                ..
            }
        )
    }

    /// The request is worth sending again: `ServerCancelled` (-32802) that asks for it
    /// (`retriggerRequest`, pulled diagnostics), or `ContentModified` (-32801).
    pub fn retrigger(&self) -> bool {
        match self {
            Self::Server {
                code: -32802, data, ..
            } => data
                .as_ref()
                .and_then(|data| data.get("retriggerRequest"))
                .and_then(Value::as_bool)
                .unwrap_or(true),
            Self::Server { code: -32801, .. } => true,
            _ => false,
        }
    }
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Server { message, .. } => f.write_str(message),
            Self::Exited => f.write_str("the language server has exited"),
            Self::Decode(error) => write!(f, "unexpected response: {error}"),
            Self::NotReady => f.write_str("the language server is starting"),
        }
    }
}

impl std::error::Error for RequestError {}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn outdated_errors() {
        let error = |code| RequestError::Server {
            code,
            message: String::new(),
            data: None,
        };
        assert!(error(-32801).is_outdated());
        assert!(error(-32800).is_outdated());
        assert!(!error(-32603).is_outdated());
        assert!(!RequestError::Exited.is_outdated());
        // Pulled diagnostics: sent again when the server asks for it.
        let cancelled = |data| RequestError::Server {
            code: -32802,
            message: "server cancelled".into(),
            data,
        };
        assert!(cancelled(Some(json!({ "retriggerRequest": true }))).retrigger());
        assert!(!cancelled(Some(json!({ "retriggerRequest": false }))).retrigger());
        assert!(cancelled(None).retrigger());
        assert!(error(-32801).retrigger());
        assert!(!error(-32800).retrigger());
        assert!(!RequestError::Exited.retrigger());
    }
}
