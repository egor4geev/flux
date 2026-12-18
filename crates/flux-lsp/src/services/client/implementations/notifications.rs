use lsp_types::{NumberOrString, WorkDoneProgress};
use serde_json::{Value, json};

use crate::api::ServerEvent;

/// Like `Shared::send_request`, the `params` are omitted when null: JSON-RPC wants an object or
/// an array there.
pub(in crate::services::client) fn notification(method: &str, params: Value) -> Value {
    let mut message = json!({ "jsonrpc": "2.0", "method": method });
    if !params.is_null() {
        message["params"] = params;
    }
    message
}

pub(in crate::services::client) fn progress_event(
    token: NumberOrString,
    progress: WorkDoneProgress,
) -> ServerEvent {
    let token = match token {
        NumberOrString::Number(n) => n.to_string(),
        NumberOrString::String(s) => s,
    };
    match progress {
        WorkDoneProgress::Begin(begin) => ServerEvent::Progress {
            token,
            title: Some(begin.title),
            message: begin.message,
            percentage: begin.percentage,
            done: false,
        },
        WorkDoneProgress::Report(report) => ServerEvent::Progress {
            token,
            title: None,
            message: report.message,
            percentage: report.percentage,
            done: false,
        },
        WorkDoneProgress::End(end) => ServerEvent::Progress {
            token,
            title: None,
            message: end.message,
            percentage: None,
            done: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsp_types::{ProgressParams, ProgressParamsValue};

    #[test]
    fn progress_events_from_work_done_progress() {
        let event = |value: Value| {
            let params: ProgressParams = serde_json::from_value(value).unwrap();
            let ProgressParamsValue::WorkDone(progress) = params.value;
            progress_event(params.token, progress)
        };
        let begin = event(json!({
            "token": "rustAnalyzer/Indexing",
            "value": { "kind": "begin", "title": "Indexing", "percentage": 0 },
        }));
        assert!(matches!(
            begin,
            ServerEvent::Progress { ref token, title: Some(ref title), percentage: Some(0), done: false, .. }
                if token == "rustAnalyzer/Indexing" && title == "Indexing"
        ));
        let report = event(json!({
            "token": 7,
            "value": { "kind": "report", "message": "3/10", "percentage": 30 },
        }));
        assert!(matches!(
            report,
            ServerEvent::Progress { ref token, title: None, message: Some(_), percentage: Some(30), done: false }
                if token == "7"
        ));
        let end = event(json!({ "token": 7, "value": { "kind": "end" } }));
        assert!(matches!(end, ServerEvent::Progress { done: true, .. }));
    }
}
