//! The app-server's stdout read line by line and routed: responses to their requests, the
//! rest as events.

use std::io::BufRead;
use std::sync::{Arc, Mutex};

use futures::channel::mpsc;
use serde_json::Value;

use crate::services::process::{PendingMap, ProcessEvent, RpcError, lock};

pub(crate) fn dispatch_incoming(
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

    // Response to a client -> server request.
    if let Some(id) = value.get("id").and_then(Value::as_u64)
        && let Some(tx) = lock(pending).remove(&id)
    {
        if let Some(err) = value.get("error").filter(|v| !v.is_null()) {
            let rpc_err = RpcError {
                code: err["code"].as_i64().unwrap_or(-32000),
                message: err["message"]
                    .as_str()
                    .unwrap_or("Unknown Codex app-server error")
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

/// Reads lines from a pipe until EOF without failing on non-UTF-8 bytes.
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
    use futures::channel::oneshot;
    use serde_json::json;
    use std::collections::HashMap;

    #[test]
    fn non_utf8_line_does_not_abort_reader() {
        let pipe: &[u8] = b"{\"ok\":1}\n\xff\xfe invalid\n{\"ok\":2}\n";
        let lines: Vec<String> = lossy_lines(pipe).collect();
        assert_eq!(
            lines,
            ["{\"ok\":1}\n", "\u{fffd}\u{fffd} invalid\n", "{\"ok\":2}\n"]
        );
    }

    #[test]
    fn dispatches_server_request_with_zero_id_independently_of_client_ids() {
        let pending: Arc<Mutex<PendingMap>> = Arc::new(Mutex::new(HashMap::new()));
        let (tx_reply, mut rx_reply) = oneshot::channel();
        lock(&pending).insert(1, tx_reply);
        let (events_tx, mut events_rx) = mpsc::unbounded();

        // Server request with id=0.
        dispatch_incoming(
            json!({"id": 0, "method": "item/fileChange/requestApproval", "params": {"itemId": "i1"}}),
            &pending,
            &events_tx,
        );
        // Server request with id=1 (same numeric value as pending client request!).
        dispatch_incoming(
            json!({"id": 1, "method": "item/commandExecution/requestApproval", "params": {"itemId": "i2"}}),
            &pending,
            &events_tx,
        );
        // Notification without id.
        dispatch_incoming(
            json!({"method": "turn/started", "params": {"threadId": "t1"}}),
            &pending,
            &events_tx,
        );
        // Response to client request id=1.
        dispatch_incoming(
            json!({"id": 1, "result": {"ok": true}}),
            &pending,
            &events_tx,
        );

        let first = events_rx.try_recv().unwrap();
        assert!(matches!(
            first,
            ProcessEvent::Request { id, ref method, .. } if id == json!(0) && method == "item/fileChange/requestApproval"
        ));
        let second = events_rx.try_recv().unwrap();
        assert!(matches!(
            second,
            ProcessEvent::Request { id, ref method, .. } if id == json!(1) && method == "item/commandExecution/requestApproval"
        ));
        let third = events_rx.try_recv().unwrap();
        assert!(matches!(
            third,
            ProcessEvent::Notification { ref method, .. } if method == "turn/started"
        ));
        let reply = rx_reply.try_recv().unwrap().unwrap().unwrap();
        assert_eq!(reply["ok"], true);
    }
}
