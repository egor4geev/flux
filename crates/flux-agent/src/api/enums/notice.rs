use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    Interrupted,
    Compacted {
        trigger: String,
        pre_tokens: Option<u64>,
        post_tokens: Option<u64>,
    },
    Retrying {
        attempt: u32,
        max: u32,
        error: Option<String>,
    },
    Error {
        kind: String,
        text: String,
    },
    Denied {
        tool: String,
        message: String,
    },
    Info {
        level: String,
        text: String,
    },
    LocalCommand {
        text: String,
        raw: Value,
    },
    Exited {
        code: Option<i32>,
        stderr: Vec<String>,
    },
    /// Blocked by the country check (`country` is `None` when location could not be determined).
    Blocked {
        country: Option<String>,
    },
}
