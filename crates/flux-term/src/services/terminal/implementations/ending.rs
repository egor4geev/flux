//! Ending what runs in a terminal while its screen stays: [`TerminalEvent::Exit`] follows.
//!
//! [`TerminalEvent::Exit`]: crate::TerminalEvent::Exit

use std::sync::atomic::Ordering;

use crate::services::terminal::Terminal;

impl Terminal {
    /// Asks the program to end as ^C does. It may take its time (a server closes its
    /// connections); [`kill`](Self::kill) doesn't wait.
    pub fn stop(&self) {
        if self.has_ended() {
            return;
        }
        #[cfg(unix)]
        self.signal(libc::SIGINT);
        // The console turns the key into its event for every program in it.
        #[cfg(windows)]
        self.write(&b"\x03"[..]);
    }

    /// Ends the program and what it started at once.
    pub fn kill(&self) {
        if self.has_ended() {
            return;
        }
        #[cfg(unix)]
        self.signal(libc::SIGKILL);
        #[cfg(windows)]
        flux_platform::process::terminate_tree(self.shell_pid);
    }

    /// Nothing runs here (any more).
    fn has_ended(&self) -> bool {
        self.is_display() || self.shared.ended.load(Ordering::Acquire)
    }

    /// Sends `signal` to what is in the foreground and to the program's own process group.
    #[cfg(unix)]
    fn signal(&self, signal: libc::c_int) {
        use std::os::fd::AsRawFd;

        use crate::services::process;

        let foreground = self
            .pty
            .as_ref()
            .and_then(|pty| process::foreground_pid(pty.as_raw_fd()));
        for group in [
            foreground.filter(|&pid| pid != self.shell_pid),
            Some(self.shell_pid),
        ]
        .into_iter()
        .flatten()
        {
            process::signal_group(group, signal);
        }
    }
}
