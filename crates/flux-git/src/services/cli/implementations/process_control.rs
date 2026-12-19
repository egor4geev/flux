use std::io::Read;
use std::process::{Child, Command};
use std::time::Duration;

use crate::services::cli::{Cancel, GitError, Output};

/// How often a cancellable command checks the flag while it runs.
const CANCEL_POLL: Duration = Duration::from_millis(50);

/// Reads stdout and stderr to the end (stderr on its own thread, passed to `on_stderr` as it comes)
/// and waits for the exit, checking `cancel` meanwhile.
pub(in crate::services::cli) fn collect(
    child: &mut Child,
    cancel: Option<&Cancel>,
    mut on_stderr: impl FnMut(&[u8]) + Send,
) -> Result<Output, GitError> {
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    std::thread::scope(|scope| {
        let reader = scope.spawn(move || {
            let mut out = Vec::new();
            stdout.read_to_end(&mut out).map(|_| out)
        });
        let errors = scope.spawn(move || {
            let mut all = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                match stderr.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        on_stderr(&buf[..n]);
                        all.extend_from_slice(&buf[..n]);
                    }
                }
            }
            all
        });
        let status = loop {
            if cancel.is_some_and(Cancel::is_canceled) {
                child.kill().ok();
                child.wait().ok();
                return Err(GitError::Canceled);
            }
            match child.try_wait()? {
                Some(status) => break status,
                None if cancel.is_some() => std::thread::sleep(CANCEL_POLL),
                None => break child.wait()?,
            }
        };
        let stdout = reader.join().expect("stdout reader")?;
        let stderr = errors.join().expect("stderr reader");
        Ok(Output {
            success: status.success(),
            stdout,
            stderr,
        })
    })
}

/// The child starts its own session: without a controlling terminal, ssh and credential helpers
/// fail instead of prompting on the terminal Flux was started from.
#[cfg(unix)]
pub(in crate::services::cli) fn new_session(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: `setsid` is async-signal-safe; nothing else runs between fork and exec.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
}

/// Windows has no controlling terminals; the child only must not open a console window.
#[cfg(windows)]
pub(in crate::services::cli) fn new_session(command: &mut Command) {
    use flux_platform::process::Background;
    command.background();
}
