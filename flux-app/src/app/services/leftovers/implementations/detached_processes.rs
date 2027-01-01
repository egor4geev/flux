#[cfg(target_os = "macos")]
use std::path::Path;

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
        .filter(|&pid| !is_service(pid))
        .filter_map(info)
        .filter(|(_, parent)| *parent == 1)
        .map(|(leftover, _)| leftover)
        .collect()
}

/// An XPC service or an app extension, macOS's own or of an installed app: launchd starts them for
/// Flux (Metal's compiler, a web view's helpers, the Open panel and what shows files in it) and
/// ends them after it. Nobody in Flux started them, and they don't keep it open.
#[cfg(target_os = "macos")]
fn is_service(pid: i32) -> bool {
    u32::try_from(pid)
        .ok()
        .and_then(flux_platform::process::executable)
        .is_some_and(|executable| in_service_bundle(&executable))
}

/// `….xpc/Contents/MacOS/…` or `….appex/Contents/MacOS/…`.
#[cfg(target_os = "macos")]
fn in_service_bundle(executable: &Path) -> bool {
    let Some(folder) = executable.parent() else {
        return false;
    };
    folder.ends_with("Contents/MacOS")
        && folder
            .ancestors()
            .nth(2)
            .and_then(Path::extension)
            .is_some_and(|kind| kind == "xpc" || kind == "appex")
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
    fn services_and_extensions_are_not_left_behind() {
        let service = |path: &str| in_service_bundle(Path::new(path));
        for path in [
            "/System/Library/Frameworks/Metal.framework/Versions/A/XPCServices/\
             MTLCompilerService.xpc/Contents/MacOS/MTLCompilerService",
            "/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/\
             com.apple.WebKit.GPU.xpc/Contents/MacOS/com.apple.WebKit.GPU",
            "/System/Library/ExtensionKit/Extensions/PhotosPicker.appex/Contents/MacOS/PhotosPicker",
            "/Applications/Notes.app/Contents/PlugIns/Preview.appex/Contents/MacOS/Preview",
        ] {
            assert!(service(path), "{path}");
        }
        for path in [
            "/Applications/Docker.app/Contents/MacOS/com.docker.backend",
            "/Applications/Docker.app/Contents/MacOS/Helper.xpc",
            "/usr/local/bin/node",
            "/tmp/build.xpc/daemon",
            "/tmp/build.xpc/Contents/MacOS/bin/daemon",
            "/",
        ] {
            assert!(!service(path), "{path}");
        }
        // Started from here, this process is what the question is about.
        assert!(!is_service(std::process::id() as i32));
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
