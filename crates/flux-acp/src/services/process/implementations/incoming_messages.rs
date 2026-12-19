//! The agent's stdout read line by line and routed: responses to their requests, the rest
//! as events.

use std::io::BufRead;
use std::sync::{Arc, Mutex};

use futures::channel::mpsc;
use serde_json::Value;

use crate::services::process::{PendingMap, ProcessEvent, RpcError, lock};

pub(in crate::services::process) fn dispatch_incoming(
    value: Value,
    pending: &Arc<Mutex<PendingMap>>,
    events_tx: &mpsc::UnboundedSender<ProcessEvent>,
) {
    let has_method = value.get("method").and_then(Value::as_str).is_some();
    let has_id = value.get("id").is_some_and(|id| !id.is_null());

    if has_method {
        let method = value["method"].as_str().unwrap_or_default().to_string();
        let params = value.get("params").cloned().unwrap_or(Value::Null);
        if has_id {
            let id = value["id"].clone();
            let _ = events_tx.unbounded_send(ProcessEvent::Request { id, method, params });
        } else {
            let _ = events_tx.unbounded_send(ProcessEvent::Notification { method, params });
        }
        return;
    }

    // Response to a client→agent request.
    if let Some(id) = value.get("id").and_then(Value::as_u64)
        && let Some(tx) = lock(pending).remove(&id)
    {
        if let Some(err) = value.get("error").filter(|v| !v.is_null()) {
            let rpc_err = RpcError {
                code: err["code"].as_i64().unwrap_or(-32000),
                message: err["message"]
                    .as_str()
                    .unwrap_or("Unknown ACP error")
                    .to_string(),
                data: err.get("data").cloned(),
            };
            let _ = tx.send(Err(rpc_err));
        } else {
            let result = value.get("result").cloned().unwrap_or(Value::Null);
            let _ = tx.send(Ok(result));
        }
    }
}

/// A pipe's lines until it closes. Bytes that aren't UTF-8 read as U+FFFD rather than end the
/// reading: a reader that stops leaves the child blocked on a full pipe.
pub(in crate::services::process) fn lossy_lines(
    mut reader: impl BufRead,
) -> impl Iterator<Item = String> {
    let mut line = Vec::new();
    std::iter::from_fn(move || {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(String::from_utf8_lossy(&line).into_owned()),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_isnt_utf8_doesnt_end_the_reading() {
        let pipe: &[u8] = b"{\"a\":1}\n\xff\xfe broken\nlast";
        let lines: Vec<String> = lossy_lines(pipe).collect();
        assert_eq!(lines, ["{\"a\":1}\n", "\u{fffd}\u{fffd} broken\n", "last"]);
    }
}
