use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::ChildStderr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::output::{LogSource, ServerLog};
use crate::services::transport::Stderr;

/// How many last lines of the server's stderr are kept for the exit reason.
const STDERR_LINES: usize = 20;

/// Every line also goes to the server's `output` (Show Log).
pub(crate) fn spawn_stderr(
    name: &str,
    stderr: ChildStderr,
    log: bool,
    output: Arc<ServerLog>,
) -> Arc<Stderr> {
    let sink = Arc::new(Stderr {
        lines: Mutex::new(VecDeque::new()),
        closed: AtomicBool::new(false),
    });
    let shared = sink.clone();
    let server = name.to_string();
    let spawned = thread::Builder::new()
        .name(format!("lsp-{name}-stderr"))
        .spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut line = Vec::new();
            while let Ok(read) = reader.read_until(b'\n', &mut line) {
                if read == 0 {
                    break;
                }
                let text = String::from_utf8_lossy(&line).trim_end().to_string();
                line.clear();
                if log {
                    eprintln!("[lsp {server}] stderr: {text}");
                }
                if text.is_empty() {
                    continue;
                }
                output.push(LogSource::Stderr, &text);
                let mut lines = shared.lines.lock().unwrap_or_else(|e| e.into_inner());
                if lines.len() == STDERR_LINES {
                    lines.pop_front();
                }
                lines.push_back(text);
            }
            shared.closed.store(true, Ordering::Release);
        });
    if spawned.is_err() {
        sink.closed.store(true, Ordering::Release);
    }
    sink
}
