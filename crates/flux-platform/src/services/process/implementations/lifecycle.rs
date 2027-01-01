use std::io;
use std::process::{Child, Command};

#[cfg(windows)]
use crate::services::process::Background;

/// Ends a program Flux started, and on Windows what it started in turn: a `.cmd` (npm's
/// `claude.cmd`, an npm language server's) runs its program as a child of `cmd.exe`, which
/// `Child::kill` alone leaves running; the Claude CLI's own commands, too. Elsewhere `Child::kill`
/// as always.
pub fn kill_tree(child: &mut Child) -> io::Result<()> {
    #[cfg(windows)]
    terminate_tree(child.id());
    child.kill()
}

/// Ends the process `pid` and what it started, at once: a program of which only the id is known
/// (a terminal's).
#[cfg(windows)]
pub fn terminate_tree(pid: u32) {
    use std::process::Stdio;
    let _ = Command::new("taskkill")
        .background()
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Spawns `command` in its own process group on Unix so [`kill_process_group`] can terminate the
/// shell and every grandchild (e.g. `cargo`/`rustc`/test binaries) cleanly on timeout or cancel.
pub fn spawn_process_group(command: &mut Command) -> io::Result<Child> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command.spawn()
}

/// Terminates a child spawned with [`spawn_process_group`] together with its entire process group
/// on Unix (`SIGKILL` to `-pgid`) or process tree on Windows (`taskkill /T /F`).
pub fn kill_process_group(child: &mut Child) -> io::Result<()> {
    kill_group_of(child.id());
    child.kill()
}

/// [`kill_process_group`] by the id of its child, for those who don't have the [`Child`] itself.
pub fn kill_group_of(pid: u32) {
    // 0 and 1 would mean Flux's own group and every process there is.
    #[cfg(unix)]
    if let Ok(pgid) = libc::pid_t::try_from(pid)
        && pgid > 1
    {
        // SAFETY: `-pgid` signals the dedicated process group created by `spawn_process_group`.
        unsafe {
            libc::kill(-pgid, libc::SIGKILL);
        }
    }
    #[cfg(windows)]
    terminate_tree(pid);
}

/// Asks a child spawned with [`spawn_process_group`] and its group to end, as ^C does. Windows has
/// no such request for a program without a console: there it ends at once, with what it started.
pub fn interrupt_process_group(child: &mut Child) -> io::Result<()> {
    #[cfg(unix)]
    {
        if let Ok(pgid) = libc::pid_t::try_from(child.id())
            && pgid > 1
        {
            // SAFETY: `-pgid` signals the dedicated process group created by `spawn_process_group`.
            unsafe {
                libc::kill(-pgid, libc::SIGINT);
            }
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        kill_process_group(child)
    }
}

/// The process is there (someone else's counts too). One that has ended has closed all it had open.
pub fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        let Ok(pid) = libc::pid_t::try_from(pid) else {
            return false;
        };
        // SAFETY: signal 0 only checks that the process exists.
        if unsafe { libc::kill(pid, 0) } == 0 {
            return true;
        }
        // EPERM: it does, someone else's.
        std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{
            CloseHandle, ERROR_ACCESS_DENIED, GetLastError, WAIT_TIMEOUT,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };
        // Not by its exit code: Windows sets that first and only then closes what the process has
        // open. A Flux started by an update found the pipe of the Flux it replaces still there,
        // handed its launch over to it and exited: no window.
        // SAFETY: the handle is checked before use and closed after.
        unsafe {
            let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if process.is_null() {
                // Denied: it does, someone else's.
                return GetLastError() == ERROR_ACCESS_DENIED;
            }
            let running = WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
            CloseHandle(process);
            running
        }
    }
}

/// Ends a process at once. Windows has no signal asking a program to end: a console program gets
/// Ctrl+C only from its own console, and a windowed Flux has none. Elsewhere `SIGKILL`.
pub fn terminate(pid: u32) -> bool {
    #[cfg(unix)]
    {
        let Ok(pid) = libc::pid_t::try_from(pid) else {
            return false;
        };
        // SAFETY: no pointers; it only sends a signal.
        unsafe { libc::kill(pid, libc::SIGKILL) == 0 }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };
        // SAFETY: the handle is checked before use and closed after.
        unsafe {
            let process = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if process.is_null() {
                return false;
            }
            let ended = TerminateProcess(process, 1) != 0;
            CloseHandle(process);
            ended
        }
    }
}

/// Starts a program that must outlive Flux: the new Flux its update starts as the old one quits
/// (flux-update's `install::folder`). On Windows it starts on its own: no console
/// (`DETACHED_PROCESS`), a process group of its own (`CREATE_NEW_PROCESS_GROUP`), out of the job
/// Flux may run in (`CREATE_BREAKAWAY_FROM_JOB`: a job that ends its processes as it closes would
/// end it with Flux; one that forbids leaving refuses with `ERROR_ACCESS_DENIED`, and it starts
/// inside then). Then it may take the foreground, which Flux has now: the system keeps the windows
/// of a program nobody clicked behind the others (`AllowSetForegroundWindow`). Elsewhere a plain
/// start.
///
/// The handles it inherits are those std's `Command` passes: its standard ones, and whatever handles
/// are inheritable in Flux — none of Flux's own (std makes its pipes' child ends inheritable only
/// while it starts a program).
pub fn spawn_detached(command: &mut Command) -> io::Result<Child> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
        use windows_sys::Win32::System::Threading::{
            CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
        let flags = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
        let child = match command
            .creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB)
            .spawn()
        {
            Err(error) if error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32) => {
                command.creation_flags(flags).spawn()
            }
            started => started,
        }?;
        // SAFETY: no pointers; it only lets the process take the foreground.
        unsafe { AllowSetForegroundWindow(child.id()) };
        Ok(child)
    }
    #[cfg(not(windows))]
    command.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program started as an update starts the new Flux outlives the process that started it:
    /// the test runs itself as that process ("parent"), which starts the test once more ("child")
    /// and exits at once; the child waits for it to be gone, then leaves a marker.
    #[cfg(windows)]
    #[test]
    fn a_detached_program_outlives_its_parent() {
        use std::process::Stdio;
        use std::time::{Duration, Instant};
        const TEST: &str = "services::process::implementations::lifecycle::tests::a_detached_program_outlives_its_parent";
        const ROLE: &str = "FLUX_TEST_DETACHED_ROLE";
        const MARKER: &str = "FLUX_TEST_DETACHED_MARKER";
        const PARENT: &str = "FLUX_TEST_DETACHED_PARENT";
        let rerun = || {
            let mut command = Command::new(std::env::current_exe().unwrap());
            command
                .args(["--exact", TEST, "--test-threads=1"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            command
        };
        match std::env::var(ROLE).as_deref() {
            Ok("parent") => {
                spawn_detached(
                    rerun()
                        .env(ROLE, "child")
                        .env(PARENT, std::process::id().to_string()),
                )
                .unwrap();
                std::process::exit(0);
            }
            Ok("child") => {
                let parent: u32 = std::env::var(PARENT).unwrap().parse().unwrap();
                let start = Instant::now();
                while alive(parent) && start.elapsed() < Duration::from_secs(20) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                let text = if alive(parent) {
                    "parent alive"
                } else {
                    "outlived"
                };
                // Whole or not at all: written aside, then renamed.
                let marker = std::env::var(MARKER).unwrap();
                std::fs::write(format!("{marker}.tmp"), text).unwrap();
                std::fs::rename(format!("{marker}.tmp"), marker).unwrap();
            }
            _ => {
                let marker = std::env::temp_dir()
                    .join(format!("flux-platform-detached-{}", std::process::id()));
                let _ = std::fs::remove_file(&marker);
                let status = rerun()
                    .env(ROLE, "parent")
                    .env(MARKER, &marker)
                    .status()
                    .unwrap();
                assert!(status.success());
                let start = Instant::now();
                while !marker.exists() {
                    assert!(
                        start.elapsed() < Duration::from_secs(60),
                        "the child left no marker"
                    );
                    std::thread::sleep(Duration::from_millis(50));
                }
                assert_eq!(std::fs::read_to_string(&marker).unwrap(), "outlived");
                let _ = std::fs::remove_file(&marker);
            }
        }
    }

    /// Who waited for a process to end may take what it had open. The test runs itself as that
    /// process: it holds a file nobody else may open and, before it, thousands of others, which
    /// Windows closes first and for a while.
    #[cfg(windows)]
    #[test]
    fn a_process_that_has_ended_holds_nothing_open() {
        use std::fs::{File, OpenOptions};
        use std::io::{BufRead, BufReader, Read, Write};
        use std::os::windows::fs::OpenOptionsExt;
        use std::process::Stdio;
        use std::time::{Duration, Instant};
        const TEST: &str = "services::process::implementations::lifecycle::tests::a_process_that_has_ended_holds_nothing_open";
        const HELD: &str = "FLUX_TEST_HELD_FILE";
        let program = std::env::current_exe().unwrap();
        if let Some(held) = std::env::var_os(HELD) {
            let _others: Vec<File> = (0..5000).map(|_| File::open(&program).unwrap()).collect();
            let _held = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .share_mode(0)
                .open(held)
                .unwrap();
            std::io::stderr().write_all(b"ready\n").unwrap();
            std::io::stdin().read_to_end(&mut Vec::new()).unwrap();
            std::process::exit(0);
        }
        let held = std::env::temp_dir().join(format!("flux-platform-held-{}", std::process::id()));
        for round in 0..10 {
            let mut child = Command::new(&program)
                .args(["--exact", TEST, "--test-threads=1"])
                .env(HELD, &held)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let mut said = String::new();
            BufReader::new(child.stderr.take().unwrap())
                .read_line(&mut said)
                .unwrap();
            assert_eq!(said, "ready\n");
            assert!(File::open(&held).is_err(), "the file isn't held");
            drop(child.stdin.take());
            let start = Instant::now();
            while alive(child.id()) {
                assert!(start.elapsed() < Duration::from_secs(60), "it doesn't end");
                std::hint::spin_loop();
            }
            let taken = File::open(&held);
            assert!(taken.is_ok(), "round {round}: {taken:?}");
            drop(taken);
            child.wait().unwrap();
        }
        let _ = std::fs::remove_file(&held);
    }

    #[test]
    fn this_process_is_alive() {
        assert!(alive(std::process::id()));
        assert!(!alive(u32::MAX - 1));
    }
}
