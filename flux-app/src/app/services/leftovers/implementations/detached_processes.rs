use crate::app::services::leftovers::Leftover;
#[cfg(target_os = "macos")]
use crate::app::services::leftovers::{all_pids, coalition_of, info};

/// The processes of Flux's coalition whose parent is launchd, Flux itself excepted.
///
/// Only runs when Flux is launched from a `.app` bundle (which has its own LaunchServices
/// coalition); a standalone binary started from a terminal shares the terminal's coalition and
/// must not enumerate or terminate unrelated daemons.
#[cfg(target_os = "macos")]
pub fn detached() -> Vec<Leftover> {
    if !in_app_bundle() {
        return Vec::new();
    }
    let me = std::process::id() as i32;
    let Some(coalition) = coalition_of(me) else {
        return Vec::new();
    };
    all_pids()
        .into_iter()
        .filter(|&pid| pid != me && pid > 1)
        .filter(|&pid| coalition_of(pid) == Some(coalition))
        // WebKit's XPC helpers are adopted by launchd too. Their lifecycle
        // belongs to the system and they exit when the web views go away.
        .filter(|&pid| !webkit_helper(pid))
        .filter_map(info)
        .filter(|(_, parent)| *parent == 1)
        .map(|(leftover, _)| leftover)
        .collect()
}

#[cfg(target_os = "macos")]
fn webkit_helper(pid: i32) -> bool {
    let mut buffer = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: proc_pidpath writes at most the length of this local buffer.
    let len = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    len > 0
        && std::str::from_utf8(&buffer[..len as usize])
            .is_ok_and(|s| is_webkit_service(s.trim_end_matches('\0')))
}

#[cfg(target_os = "macos")]
fn is_webkit_service(path: &str) -> bool {
    const ROOT: &str = "/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/";
    let Some((bundle, executable)) = path
        .strip_prefix(ROOT)
        .and_then(|path| path.split_once(".xpc/Contents/MacOS/"))
    else {
        return false;
    };
    bundle == executable && bundle.starts_with("com.apple.WebKit.") && !bundle.contains('/')
}

#[cfg(target_os = "macos")]
fn in_app_bundle() -> bool {
    std::env::current_exe()
        .ok()
        .is_some_and(|path| path.to_string_lossy().contains(".app/Contents/MacOS/"))
}

#[cfg(not(target_os = "macos"))]
pub fn detached() -> Vec<Leftover> {
    Vec::new()
}

/// How long the processes have to end after SIGTERM before they are killed: one that ignores it
/// would keep Flux "open" in the Dock after the user chose to terminate it.
#[cfg(target_os = "macos")]
const TERMINATE_GRACE: std::time::Duration = std::time::Duration::from_millis(1500);

/// Asks the processes to end (SIGTERM) and kills those still running after [`TERMINATE_GRACE`],
/// skipping a pid that now belongs to another process.
#[cfg(target_os = "macos")]
pub fn terminate(leftovers: &[Leftover]) {
    signal(leftovers, libc::SIGTERM);
    let deadline = std::time::Instant::now() + TERMINATE_GRACE;
    while leftovers.iter().any(still_running) {
        if std::time::Instant::now() >= deadline {
            signal(leftovers, libc::SIGKILL);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// The process is the one counted (not a reused pid) and hasn't ended.
#[cfg(target_os = "macos")]
fn still_running(leftover: &Leftover) -> bool {
    info(leftover.pid).is_some_and(|(now, _)| now.started == leftover.started)
}

#[cfg(target_os = "macos")]
pub(in crate::app::services::leftovers) fn signal(leftovers: &[Leftover], signal: libc::c_int) {
    for leftover in leftovers.iter().filter(|leftover| still_running(leftover)) {
        // SAFETY: `kill` only sends a signal; a pid that is gone makes it fail.
        unsafe {
            libc::kill(leftover.pid, signal);
        }
    }
}

/// Elsewhere none are found ([`detached`]).
#[cfg(not(target_os = "macos"))]
pub fn terminate(_leftovers: &[Leftover]) {}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn only_system_webkit_services_are_excluded() {
        let root = "/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices";
        for suffix in [
            "GPU",
            "Networking",
            "WebContent",
            "WebContent.EnhancedSecurity",
        ] {
            let name = format!("com.apple.WebKit.{suffix}");
            let path = format!("{root}/{name}.xpc/Contents/MacOS/{name}");
            assert!(is_webkit_service(&path));
            assert!(!is_webkit_service(&format!("/tmp{path}")));
            assert!(!is_webkit_service(&format!("{path}-copy")));
        }
        assert!(!webkit_helper(std::process::id() as i32));
    }

    #[test]
    fn terminate_kills_a_process_that_ignores_sigterm() {
        // A shell that traps SIGTERM: only SIGKILL ends it.
        let mut child = std::process::Command::new("/bin/sh")
            .args(["-c", "trap '' TERM; while :; do sleep 0.05; done"])
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let (leftover, _) = info(child.id() as i32).unwrap();
        let started = std::time::Instant::now();
        terminate(std::slice::from_ref(&leftover));
        let status = child.wait().unwrap();
        assert!(!status.success());
        assert!(started.elapsed() < TERMINATE_GRACE + std::time::Duration::from_secs(1));
    }

    #[test]
    fn the_test_runner_leaves_nothing_detached_behind_it() {
        // The test process itself is never counted, whatever the coalition holds.
        let me = std::process::id() as i32;
        assert!(detached().iter().all(|leftover| leftover.pid != me));
    }
}
