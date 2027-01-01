//! Ending what runs in a terminal while its screen stays: [`TerminalEvent::Exit`] follows; and
//! whether it takes the keys for itself.
//!
//! [`TerminalEvent::Exit`]: crate::TerminalEvent::Exit

#[cfg(unix)]
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::atomic::Ordering;

#[cfg(unix)]
use crate::services::process;
#[cfg(unix)]
use crate::services::terminal::Shared;
use crate::services::terminal::Terminal;

impl Terminal {
    /// Asks the program to end as ^C does. It may take its time (a server closes its
    /// connections); [`kill`](Self::kill) doesn't wait.
    pub fn stop(&self) {
        if self.has_ended() {
            return;
        }
        self.shared.stopped.store(true, Ordering::Release);
        #[cfg(unix)]
        signal(self.pty.as_ref(), self.shell_pid, libc::SIGINT);
        // The console turns the key into its event for every program in it.
        #[cfg(windows)]
        self.write(&b"\x03"[..]);
    }

    /// Ends the program and what it started at once.
    pub fn kill(&self) {
        self.killer()();
    }

    /// What does [`kill`](Self::kill) without the terminal in hand: when Flux quits, there is only
    /// a moment for the program to end by itself, and no way back to the terminal after it.
    pub fn killer(&self) -> impl FnOnce() + Send + 'static + use<> {
        let shared = self.shared.clone();
        let shell_pid = self.shell_pid;
        #[cfg(unix)]
        let pty = self.pty.as_ref().and_then(|pty| pty.try_clone().ok());
        move || {
            // 0 — there never was a program.
            if shell_pid == 0 || shared.ended.load(Ordering::Acquire) {
                return;
            }
            #[cfg(unix)]
            signal(pty.as_ref(), shell_pid, libc::SIGKILL);
            #[cfg(windows)]
            flux_platform::process::terminate_tree(shell_pid);
        }
    }

    /// The program reads the keys one by one (a REPL, a full-screen program), not line by line.
    pub fn reads_keys(&self) -> bool {
        if self.has_ended() {
            return false;
        }
        #[cfg(unix)]
        return (self.pty.as_ref()).is_some_and(|pty| process::reads_keys(pty.as_raw_fd()));
        // The console doesn't tell it; such programs mostly ask the terminal for something.
        #[cfg(windows)]
        {
            let mode = self.mode();
            mode.alt_screen || mode.bracketed_paste || mode.app_cursor
        }
    }

    /// Nothing runs here (any more).
    fn has_ended(&self) -> bool {
        self.is_display() || self.shared.ended.load(Ordering::Acquire)
    }
}

#[cfg(unix)]
impl Shared {
    /// The program has just ended. If it was asked to, so does what it leaves in its group: a shell
    /// starts its `&` deaf to ^C, and a server would keep its port. The group's number can't be
    /// another one's yet.
    pub(in crate::services::terminal) fn end_rest(&self) {
        if self.stopped.load(Ordering::Acquire)
            && let Some(&program) = self.program.get()
        {
            process::signal_group(program, libc::SIGKILL);
        }
    }
}

/// Sends `signal` to what is in the foreground of `pty` and to the program's own process group.
#[cfg(unix)]
fn signal(pty: Option<&OwnedFd>, shell_pid: u32, signal: libc::c_int) {
    let foreground = pty.and_then(|pty| process::foreground_pid(pty.as_raw_fd()));
    let other = foreground.filter(|&pid| pid != shell_pid);
    for group in other.into_iter().chain([shell_pid]) {
        process::signal_group(group, signal);
    }
}
