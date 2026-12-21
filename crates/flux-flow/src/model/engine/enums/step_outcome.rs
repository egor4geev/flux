use serde_json::Value;

use crate::event::PauseReason;

pub(in crate::model::engine) enum StepOutcome {
    Next {
        port: String,
        input: Value,
        output: Value,
    },
    Skipped {
        port: String,
        reason: String,
        input: Value,
    },
    Paused {
        reason: PauseReason,
        pause_port: Option<String>,
        input: Value,
    },
    WaitingApproval {
        input: Value,
        output: Value,
    },
    Failed {
        sanitized_summary: String,
        full_error: String,
        input: Value,
    },
    Cancelled,
}
