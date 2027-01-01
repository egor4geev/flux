#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
use std::path::PathBuf;

use crate::services::process::ProcessEntry;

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

/// The full path of a process's executable (see the Windows version).
#[cfg(target_os = "macos")]
pub fn executable(pid: u32) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let pid = libc::pid_t::try_from(pid).ok()?;
    let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the kernel writes at most the buffer's length into it and returns how much it wrote.
    let written = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
    path.truncate(usize::try_from(written).ok().filter(|&it| it > 0)?);
    Some(PathBuf::from(std::ffi::OsString::from_vec(path)))
}

/// The full path of a process's executable (see the Windows version).
#[cfg(target_os = "linux")]
pub fn executable(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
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

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use std::process::Command;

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

    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    #[test]
    fn this_process_has_its_executable() {
        let path = executable(std::process::id()).expect("the test's executable");
        assert_eq!(
            path.file_name(),
            std::env::current_exe().unwrap().file_name()
        );
        assert_eq!(executable(4_000_000_000), None);
    }
}
