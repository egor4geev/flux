//! The threads on the CLI's pipes: lines written to stdin, frames read from stdout, the
//! last lines of stderr kept.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use futures::channel::mpsc as async_mpsc;

use crate::protocol::{self, Incoming};
use crate::services::process::{EXIT_GRACE, ProcessEvent, Waiters, lock};

/// How many last lines of the CLI's stderr are kept for the exit reason.
const STDERR_LINES: usize = 20;

pub(in crate::services::process) fn spawn_writer(
    stdin: ChildStdin,
    lines: mpsc::Receiver<Vec<u8>>,
    _log: bool,
) -> io::Result<()> {
    thread::Builder::new()
        .name("claude-writer".into())
        .spawn(move || {
            let mut stdin = stdin;
            for line in lines {
                if stdin.write_all(&line).and_then(|()| stdin.flush()).is_err() {
                    break;
                }
            }
            // The channel closed: dropping stdin tells the CLI to finish.
        })?;
    Ok(())
}

pub(in crate::services::process) fn spawn_stderr(
    stderr: impl Read + Send + 'static,
    log: bool,
) -> io::Result<Arc<Mutex<VecDeque<String>>>> {
    let lines = Arc::new(Mutex::new(VecDeque::new()));
    let shared = lines.clone();
    thread::Builder::new()
        .name("claude-stderr".into())
        .spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if log {
                    eprintln!("[claude] stderr: {line}");
                }
                if line.trim().is_empty() {
                    continue;
                }
                let mut lines = lock(&shared);
                if lines.len() == STDERR_LINES {
                    lines.pop_front();
                }
                lines.push_back(line);
            }
        })?;
    Ok(lines)
}

pub(in crate::services::process) fn spawn_reader(
    stdout: impl Read + Send + 'static,
    child: Arc<Mutex<Child>>,
    waiters: Waiters,
    stderr: Arc<Mutex<VecDeque<String>>>,
    events: async_mpsc::UnboundedSender<ProcessEvent>,
    log: bool,
) -> io::Result<()> {
    thread::Builder::new()
        .name("claude-reader".into())
        .spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                if log {
                    eprintln!("[claude] < {}", line.trim_end());
                }
                let Some(frame) = protocol::parse_line(&line) else {
                    continue;
                };
                // Answers to Flux's own requests go to whoever waits for them.
                if let Incoming::Response { id, result } = &frame
                    && let Some(waiter) = lock(&waiters).remove(id)
                {
                    waiter.send(result.clone()).ok();
                    continue;
                }
                if events
                    .unbounded_send(ProcessEvent::Frame(Box::new(frame)))
                    .is_err()
                {
                    break;
                }
            }
            // stdout closed: the process is exiting.
            let deadline = Instant::now() + EXIT_GRACE;
            let code = loop {
                match lock(&child).try_wait() {
                    Ok(Some(status)) => break status.code(),
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(20))
                    }
                    _ => {
                        let mut child = lock(&child);
                        let _ = flux_platform::process::kill_process_group(&mut child);
                        break child.wait().ok().and_then(|status| status.code());
                    }
                }
            };
            // Requests left without an answer are canceled (their senders drop).
            lock(&waiters).clear();
            // Give the stderr thread a moment to read the last lines.
            thread::sleep(Duration::from_millis(30));
            let stderr = lock(&stderr).iter().cloned().collect();
            events
                .unbounded_send(ProcessEvent::Exited { code, stderr })
                .ok();
        })?;
    Ok(())
}
