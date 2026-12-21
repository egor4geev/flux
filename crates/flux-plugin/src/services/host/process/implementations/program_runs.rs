//! A running program: its output forwarded, its end, stopping it, how it is shown in the log.

use std::io::Read;
use std::process::ExitStatus;
#[cfg(windows)]
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use crate::api::bindings::flux::plugin::process;
use crate::api::events::Event;
use crate::runtime::EventSender;

/// The largest piece of output in one `process-output` event.
pub(in crate::services::host::process) const CHUNK: usize = 64 * 1024;

/// After SIGTERM a program has this long before SIGKILL.
#[cfg(unix)]
const KILL_GRACE: Duration = Duration::from_secs(2);

pub(in crate::services::host::process) fn no_program(process: u64) -> String {
    format!("No program {process}: it has ended, or it isn't the plugin's")
}

/// A program's output to the plugin, a chunk per event, until the pipe ends or the plugin is gone.
pub(in crate::services::host::process) fn forward(
    mut pipe: Box<dyn Read + Send>,
    id: u64,
    channel: process::OutputChannel,
    events: &EventSender,
) {
    let mut buffer = vec![0; CHUNK];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                let output = process::ProcessOutput {
                    process: id,
                    channel,
                    bytes: buffer[..read].to_vec(),
                };
                if !events.send(Event::ProcessOutput(output)) {
                    break;
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

/// Waits for both pipes' readers to end, until `until`.
pub(in crate::services::host::process) fn wait_drained(drained: &Receiver<()>, until: Instant) {
    for _ in 0..2 {
        let left = until.saturating_duration_since(Instant::now());
        if drained.recv_timeout(left).is_err() {
            break;
        }
    }
}

/// Ends a program and what it started (its process group): SIGTERM now, SIGKILL if it still runs
/// after [`KILL_GRACE`] — on a thread of its own: nobody waits for it.
#[cfg(unix)]
pub(in crate::services::host::process) fn terminate(group: i32, ended: Arc<AtomicBool>) {
    if ended.load(Ordering::SeqCst) || group <= 0 {
        return;
    }
    signal(group, libc::SIGTERM);
    let _ = thread::Builder::new()
        .name("plugin program kill".into())
        .spawn(move || {
            thread::sleep(KILL_GRACE);
            if !ended.load(Ordering::SeqCst) {
                signal(group, libc::SIGKILL);
            }
        });
}

/// Windows: the program's whole process tree ends at once (`taskkill /T /F`), on a thread of its
/// own.
#[cfg(windows)]
pub(in crate::services::host::process) fn terminate(group: i32, ended: Arc<AtomicBool>) {
    use flux_platform::process::Background;
    if ended.load(Ordering::SeqCst) || group <= 0 {
        return;
    }
    let _ = thread::Builder::new()
        .name("plugin program kill".into())
        .spawn(move || {
            let _ = Command::new("taskkill")
                .args(["/T", "/F", "/PID", &group.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .background()
                .status();
        });
}

#[cfg(unix)]
fn signal(group: i32, signal: libc::c_int) {
    // SAFETY: `kill` only sends a signal; a negative pid is the process group of a program this
    // plugin started (a group of its own), not reaped yet.
    unsafe {
        libc::kill(-group, signal);
    }
}

/// The exit code; none when a signal ended the program.
pub(in crate::services::host::process) fn exit_code(status: &ExitStatus) -> Option<i32> {
    status.code()
}

/// The program as the log shows it: its name and arguments, cut short.
pub(in crate::services::host::process) fn shown(command: &process::Command) -> String {
    let mut text = command.program.clone();
    for arg in &command.args {
        text.push(' ');
        text.push_str(arg);
    }
    if text.chars().count() > 200 {
        text = text.chars().take(200).collect::<String>() + "…";
    }
    text
}

pub(in crate::services::host::process) fn seconds(duration: Duration) -> String {
    if duration < Duration::from_secs(1) {
        format!("{} ms", duration.as_millis())
    } else {
        format!("{} s", duration.as_secs())
    }
}
