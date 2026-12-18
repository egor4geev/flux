//! Starting and finding other programs: git, language servers, the Claude CLI, the plugins'
//! programs, `!` commands.

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

/// A program Flux starts for its own work, out of sight.
pub trait Background {
    /// On Windows a console program started by a windowed app opens a console window of its own:
    /// every git call would flash one. `CREATE_NO_WINDOW` gives it a console nobody sees. Elsewhere
    /// nothing changes.
    fn background(&mut self) -> &mut Self;
}

impl Background for Command {
    fn background(&mut self) -> &mut Self {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            self.creation_flags(CREATE_NO_WINDOW);
        }
        self
    }
}

/// A file the system runs as a program: one with an executable bit (a link to one counts:
/// Homebrew's programs are links); on Windows — one with an extension `PATHEXT` lists.
pub fn is_executable(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(file)
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(windows)]
    {
        let extension = file.extension().map(|ext| ext.to_string_lossy());
        file.is_file()
            && extension.is_some_and(|ext| {
                path_extensions().any(|known| known[1..].eq_ignore_ascii_case(&ext))
            })
    }
}

/// The files a program name may be in one folder: the name itself, and on Windows a bare name with
/// each extension of `PATHEXT` (`cargo` → `cargo.exe`, `npx` → `npx.cmd`).
pub fn program_files(dir: &Path, program: &str) -> Vec<PathBuf> {
    let mut files = vec![dir.join(program)];
    if cfg!(windows) && Path::new(program).extension().is_none() {
        files.extend(path_extensions().map(|ext| dir.join(format!("{program}{ext}"))));
    }
    files
}

/// The program a name stands for in the folders of `path` (a `PATH` value), first found first.
pub fn find_in_path(program: &str, path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .flat_map(|dir| program_files(&dir, program))
        .find(|file| is_executable(file))
}

/// Where Windows installers put programs: `%ProgramFiles%` (and its 64- and 32-bit variants), then
/// the per-user `%LOCALAPPDATA%\Programs` (Git for Windows installed for one user goes there).
/// Empty elsewhere.
pub fn program_dirs() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    let found = ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain(std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("Programs")));
    for dir in found {
        if !dir.as_os_str().is_empty() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// Windows' program extensions, `.exe` first: `PATHEXT`, lowercased.
fn path_extensions() -> impl Iterator<Item = String> {
    let extensions = std::env::var("PATHEXT").unwrap_or_default();
    let extensions = if extensions.is_empty() {
        ".COM;.EXE;.BAT;.CMD".to_string()
    } else {
        extensions
    };
    extensions
        .split(';')
        .filter(|ext| ext.len() > 1 && ext.starts_with('.'))
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .into_iter()
}

/// Ends a program Flux started, and on Windows what it started in turn: a `.cmd` (npm's
/// `claude.cmd`, an npm language server's) runs its program as a child of `cmd.exe`, which
/// `Child::kill` alone leaves running; the Claude CLI's own commands, too. Elsewhere `Child::kill`
/// as always.
pub fn kill_tree(child: &mut Child) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::process::Stdio;
        let _ = Command::new("taskkill")
            .background()
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    child.kill()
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
    #[cfg(unix)]
    {
        if let Ok(pgid) = libc::pid_t::try_from(child.id())
            && pgid > 0
        {
            // SAFETY: `-pgid` signals the dedicated process group created by `spawn_process_group`.
            unsafe {
                libc::kill(-pgid, libc::SIGKILL);
            }
        }
        child.kill()
    }
    #[cfg(windows)]
    {
        kill_tree(child)
    }
}

/// The process is there (someone else's counts too).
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
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError};
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        /// `GetExitCodeProcess` of a process still running.
        const STILL_ACTIVE: u32 = 259;
        // SAFETY: the handle is checked before use and closed after.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                // Denied: it does, someone else's.
                return GetLastError() == ERROR_ACCESS_DENIED;
            }
            let mut code = 0;
            let running = GetExitCodeProcess(process, &mut code) != 0 && code == STILL_ACTIVE;
            CloseHandle(process);
            running
        }
    }
}

/// Nobody reads this process's stderr: it is closed or `/dev/null` (Finder, the Dock and `open`
/// start apps so); on Windows a windowed app has none at all.
pub fn stderr_unread() -> bool {
    #[cfg(unix)]
    // SAFETY: fstat and stat write only into the zeroed structs, which outlive the calls.
    unsafe {
        let mut stderr: libc::stat = std::mem::zeroed();
        if libc::fstat(libc::STDERR_FILENO, &mut stderr) != 0 {
            return true;
        }
        let mut null: libc::stat = std::mem::zeroed();
        if libc::stat(c"/dev/null".as_ptr(), &mut null) != 0 {
            return false;
        }
        (stderr.st_mode & libc::S_IFMT) == libc::S_IFCHR && stderr.st_rdev == null.st_rdev
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE};
        // SAFETY: only reads the process's standard handle.
        let handle = unsafe { GetStdHandle(STD_ERROR_HANDLE) };
        handle.is_null() || handle == INVALID_HANDLE_VALUE
    }
}

/// Sends this process's stderr (what Rust's `eprintln!` and panics write) into `file`.
pub fn redirect_stderr(file: &File) -> bool {
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        // SAFETY: both descriptors are open; dup2 replaces fd 2 atomically.
        unsafe { libc::dup2(file.as_raw_fd(), libc::STDERR_FILENO) >= 0 }
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Console::{STD_ERROR_HANDLE, SetStdHandle};
        // SAFETY: the handle stays open while the log keeps the file; Rust's stderr asks for the
        // standard handle at every write.
        unsafe { SetStdHandle(STD_ERROR_HANDLE, file.as_raw_handle()) != 0 }
    }
}

/// A process in the system's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessEntry {
    pub pid: u32,
    /// The process that started it. Windows reuses ids: once the parent has ended, its id may
    /// belong to a newer process ([`descendants`] checks the start times).
    pub parent: u32,
    /// The executable's file name: `cargo.exe`.
    pub name: String,
}

/// The processes running now, in the system's order (Windows: a Toolhelp32 snapshot; macOS:
/// libproc, a call per process — the processes of other users it can't read are left out).
#[cfg(windows)]
pub fn list() -> Vec<ProcessEntry> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    let mut list = Vec::new();
    // SAFETY: the snapshot is checked before use and closed after; each entry is written by the
    // calls, its size set first as they require.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot.is_null() || snapshot == INVALID_HANDLE_VALUE {
            return list;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let name = &entry.szExeFile;
            let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            list.push(ProcessEntry {
                pid: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: String::from_utf16_lossy(&name[..len]),
            });
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    list
}

/// The processes running now (see the Windows version).
#[cfg(target_os = "macos")]
pub fn list() -> Vec<ProcessEntry> {
    all_pids()
        .into_iter()
        .filter_map(|pid| {
            let info = bsd_info(pid)?;
            let name = &info.pbi_name;
            let name: &[libc::c_char] = if name[0] != 0 { name } else { &info.pbi_comm };
            let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            let bytes: Vec<u8> = name[..len].iter().map(|&c| c as u8).collect();
            Some(ProcessEntry {
                pid,
                parent: info.pbi_ppid,
                name: String::from_utf8_lossy(&bytes).into_owned(),
            })
        })
        .collect()
}

/// When a process started, in microseconds since 1970: a child starts after its parent, which
/// tells a real parent from a newer process with a reused id.
#[cfg(target_os = "macos")]
pub fn started(pid: u32) -> Option<u64> {
    let info = bsd_info(pid)?;
    Some(info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
}

#[cfg(target_os = "macos")]
fn all_pids() -> Vec<u32> {
    use std::mem::size_of;
    // SAFETY: a null buffer asks for the count; the second call fills at most the buffer.
    unsafe {
        let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
        if count <= 0 {
            return Vec::new();
        }
        let mut pids: Vec<libc::pid_t> = vec![0; count as usize + 64];
        let bytes = (pids.len() * size_of::<libc::pid_t>()) as libc::c_int;
        let filled = libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes);
        pids.truncate(filled.max(0) as usize);
        pids.into_iter()
            .filter_map(|pid| u32::try_from(pid).ok())
            .filter(|&pid| pid != 0)
            .collect()
    }
}

#[cfg(target_os = "macos")]
fn bsd_info(pid: u32) -> Option<libc::proc_bsdinfo> {
    use std::mem::{MaybeUninit, size_of};
    let pid = libc::pid_t::try_from(pid).ok()?;
    let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: the kernel writes at most `size` bytes into `info`.
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    // SAFETY: the whole struct was written.
    (written == size).then(|| unsafe { info.assume_init() })
}

/// When a process started, in Windows' ticks (100 ns since 1601): a child starts after its parent,
/// which tells a real parent from a newer process with a reused id.
#[cfg(windows)]
pub fn started(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: the handle is checked before use and closed after; the times are plain structs the
    // call writes.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let (mut created, mut exited, mut kernel, mut user): (
            FILETIME,
            FILETIME,
            FILETIME,
            FILETIME,
        ) = std::mem::zeroed();
        let read = GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user);
        CloseHandle(process);
        (read != 0)
            .then(|| (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
    }
}

/// The full path of a process's executable.
#[cfg(windows)]
pub fn executable(pid: u32) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    // SAFETY: the handle is checked before use and closed after; the buffer outlives the call,
    // which writes at most `len` characters and sets `len` to what it wrote.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        // The name comes back through a counted string of at most 65 535 bytes: a buffer of 32 768
        // characters (65 536 bytes) is more than it holds. A usual size first, then the most.
        let mut path = None;
        for size in [1024, 32_767] {
            let mut buffer = vec![0u16; size];
            let mut len = size as u32;
            let read = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                buffer.as_mut_ptr(),
                &mut len,
            );
            if read != 0 {
                buffer.truncate(len as usize);
                path = Some(PathBuf::from(std::ffi::OsString::from_wide(&buffer)));
                break;
            }
        }
        CloseHandle(process);
        path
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

/// The processes `ancestor` started, the ones they started, and so on. A link counts only when the
/// child started after its parent (`started`; unknown — it doesn't): a process whose parent ended
/// may name an id Windows has given to a newer process since.
pub fn descendants(
    list: &[ProcessEntry],
    ancestor: u32,
    started: impl Fn(u32) -> Option<u64>,
) -> Vec<u32> {
    let mut found = Vec::new();
    let mut parents = vec![(ancestor, started(ancestor))];
    while let Some((parent, parent_started)) = parents.pop() {
        let Some(parent_started) = parent_started else {
            continue;
        };
        for entry in list.iter().filter(|entry| entry.parent == parent) {
            if entry.pid == ancestor || entry.pid == parent || found.contains(&entry.pid) {
                continue;
            }
            let child_started = started(entry.pid);
            if child_started.is_some_and(|at| at >= parent_started) {
                found.push(entry.pid);
                parents.push((entry.pid, child_started));
            }
        }
    }
    found
}

/// How many times longer a test may wait for a program it starts: 4 on Windows, 1 elsewhere.
/// Windows starts processes several times slower than macOS, a GitHub Windows runner the slowest:
/// on 2026-12-17 three CI runs in a row timed out in tests waiting for a child process, each time in
/// other ones, and every one passed on a rerun.
pub const TEST_WAIT_SCALE: u32 = if cfg!(windows) { 4 } else { 1 };

/// The limit of a test's wait that includes starting a child process (a fake agent, a shell, a
/// language server, a plugin's program), scaled by [`TEST_WAIT_SCALE`]. Only the limits of waits for
/// something to happen; a limit that proves something didn't happen stays as it is, unless the
/// scaled one is still well under what it rules out.
pub const fn test_wait(limit: std::time::Duration) -> std::time::Duration {
    limit.saturating_mul(TEST_WAIT_SCALE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(pid: u32, parent: u32, name: &str) -> ProcessEntry {
        ProcessEntry {
            pid,
            parent,
            name: name.to_string(),
        }
    }

    /// Children and grandchildren are found; a process naming an ended parent's id that a newer
    /// process got since is not.
    #[test]
    fn descendants_started_after_their_parents() {
        let list = [
            entry(10, 1, "flux.exe"),
            entry(20, 10, "pwsh.exe"),
            entry(30, 20, "node.exe"),
            entry(40, 10, "claude.exe"),
            // Started before Flux, by a process whose id Flux got later.
            entry(50, 10, "old.exe"),
            entry(60, 2, "other.exe"),
        ];
        let started = |pid: u32| match pid {
            50 => Some(5),
            60 => Some(1),
            pid => Some(u64::from(pid) * 10),
        };
        let mut found = descendants(&list, 10, started);
        found.sort();
        assert_eq!(found, [20, 30, 40]);
        // A parent whose start can't be read leads nowhere.
        assert!(descendants(&list, 10, |_| None).is_empty());
    }

    /// The list has this process under its parent, and the test's own child is its descendant.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_list_has_this_process_and_its_child() {
        let mut child = Command::new("/bin/sleep").arg("5").spawn().unwrap();
        let list = list();
        let own = std::process::id();
        let me = list
            .iter()
            .find(|entry| entry.pid == own)
            .expect("this process");
        assert_ne!(me.parent, 0);
        let found = descendants(&list, own, started);
        let _ = child.kill();
        let _ = child.wait();
        assert!(found.contains(&child.id()), "{found:?}");
        let sleep = list.iter().find(|entry| entry.pid == child.id()).unwrap();
        assert_eq!(sleep.name, "sleep");
    }

    #[cfg(windows)]
    #[test]
    fn this_process_has_its_executable() {
        let path = executable(std::process::id()).expect("the test's executable");
        assert_eq!(
            path.file_name(),
            std::env::current_exe().unwrap().file_name()
        );
    }

    /// A program started as an update starts the new Flux outlives the process that started it:
    /// the test runs itself as that process ("parent"), which starts the test once more ("child")
    /// and exits at once; the child waits for it to be gone, then leaves a marker.
    #[cfg(windows)]
    #[test]
    fn a_detached_program_outlives_its_parent() {
        use std::process::Stdio;
        use std::time::{Duration, Instant};
        const TEST: &str = "process::tests::a_detached_program_outlives_its_parent";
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

    #[test]
    fn this_process_is_alive() {
        assert!(alive(std::process::id()));
        assert!(!alive(u32::MAX - 1));
    }

    #[test]
    fn programs_are_found_in_the_path() {
        let dir = std::env::temp_dir().join(format!("flux-platform-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        #[cfg(unix)]
        let program = {
            use std::os::unix::fs::PermissionsExt;
            let program = dir.join("tool");
            std::fs::write(&program, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            program
        };
        #[cfg(windows)]
        let program = {
            let program = dir.join("tool.cmd");
            std::fs::write(&program, "@echo off\r\n").unwrap();
            program
        };
        std::fs::write(dir.join("text"), "").unwrap();
        let path = std::env::join_paths([Path::new("/nowhere"), &dir]).unwrap();
        assert_eq!(find_in_path("tool", &path), Some(program));
        assert_eq!(find_in_path("text", &path), None);
        assert_eq!(find_in_path("missing", &path), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
