#[cfg(windows)]
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
#[cfg(unix)]
use std::thread;
#[cfg(unix)]
use std::time::Duration;

use crate::services::shell::ShellCommand;

#[cfg(unix)]
const KILL_GRACE: Duration = Duration::from_secs(2);

impl ShellCommand {
    #[cfg(unix)]
    pub fn stop(&self) {
        if self.ended.load(Ordering::SeqCst) || self.group <= 0 {
            return;
        }
        signal(self.group, libc::SIGTERM);
        let (group, ended) = (self.group, self.ended.clone());
        let _ = thread::Builder::new()
            .name("flux shell kill".into())
            .spawn(move || {
                thread::sleep(KILL_GRACE);
                if !ended.load(Ordering::SeqCst) {
                    signal(group, libc::SIGKILL);
                }
            });
    }

    #[cfg(windows)]
    pub fn stop(&self) {
        use flux_platform::process::Background;
        if self.ended.load(Ordering::SeqCst) || self.group <= 0 {
            return;
        }
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &self.group.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .background()
            .status();
    }

    pub fn pid(&self) -> u32 {
        self.group as u32
    }
}

#[cfg(unix)]
fn signal(group: i32, signal: libc::c_int) {
    // SAFETY: `kill` sends a signal to the process group started by `spawn` above.
    unsafe {
        libc::kill(-group, signal);
    }
}
