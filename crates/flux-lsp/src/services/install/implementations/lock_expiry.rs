use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::services::install::WINDOWS;

/// An install lock older than this is taken over even if its process looks alive (a pid reused by
/// another process).
const LOCK_MAX_AGE: Duration = Duration::from_secs(30 * 60);

pub(in crate::services::install) fn lock_is_stale(path: &Path) -> bool {
    let age = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .unwrap_or_default();
    if age > LOCK_MAX_AGE {
        return true;
    }
    match fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok())
    {
        Some(pid) => !process_alive(pid),
        // Being written right now, unless it has been empty for a while (a crash between create
        // and write).
        None => age > Duration::from_secs(5),
    }
}

fn process_alive(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    if WINDOWS {
        return flux_platform::process::alive(pid);
    }
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}
