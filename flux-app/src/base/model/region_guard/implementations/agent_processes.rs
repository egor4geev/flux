//! Stopping an agent's processes when its country is refused.

#[cfg(target_os = "macos")]
use std::time::Duration;

/// A terminal process gets SIGTERM (it restores the terminal), then SIGKILL after this.
#[cfg(target_os = "macos")]
const TERM_GRACE: Duration = Duration::from_secs(2);

/// Ends every descendant process matching `names` (e.g. `["claude"]` or `["agy"]`) started by this
/// Flux directly or through its terminals: SIGTERM, then SIGKILL after [`TERM_GRACE`].
#[cfg(target_os = "macos")]
pub(in crate::base::model::region_guard) fn stop_agent_processes(names: &[String]) {
    let me = std::process::id() as libc::pid_t;
    let found: Vec<libc::pid_t> = processes::all()
        .into_iter()
        .filter(|&pid| {
            pid != me && processes::matches_agent(pid, names) && processes::descends(pid, me)
        })
        .collect();
    if found.is_empty() {
        return;
    }
    log::warn!(
        "country check: stopping {} processes matching {:?}",
        found.len(),
        names
    );
    for &pid in &found {
        // SAFETY: a signal to a descendant process found above.
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
    std::thread::sleep(TERM_GRACE);
    for &pid in &found {
        if processes::matches_agent(pid, names) && processes::descends(pid, me) {
            // SAFETY: as above; it is still that process.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
    }
}

#[cfg(windows)]
pub(in crate::base::model::region_guard) fn stop_agent_processes(names: &[String]) {
    use flux_platform::process;

    let me = std::process::id();
    let list = process::list();
    let found: Vec<u32> = process::descendants(&list, me, process::started)
        .into_iter()
        .filter(|&pid| processes::matches_agent(pid, names))
        .collect();
    if found.is_empty() {
        return;
    }
    log::warn!(
        "country check: stopping {} processes matching {:?}",
        found.len(),
        names
    );
    for pid in found {
        process::terminate(pid);
    }
}

/// Returns true when `executable` (and lazily `arguments` for Node) matches any of `names`.
pub(crate) fn matches_agent_program(
    executable: &str,
    names: &[String],
    arguments: impl FnOnce() -> String,
) -> bool {
    let file = executable.rsplit(['/', '\\']).next().unwrap_or_default();
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    if names.iter().any(|name| {
        let want = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
        stem.eq_ignore_ascii_case(want)
    }) {
        return true;
    }
    let wants_claude = names.iter().any(|n| n.eq_ignore_ascii_case("claude"));
    wants_claude
        && stem.eq_ignore_ascii_case("node")
        && arguments()
            .replace('\\', "/")
            .contains("@anthropic-ai/claude-code")
}

#[cfg(windows)]
mod processes {
    pub fn matches_agent(pid: u32, names: &[String]) -> bool {
        let Some(path) = flux_platform::process::executable(pid) else {
            return false;
        };
        super::matches_agent_program(&path.to_string_lossy(), names, || {
            command_line(pid).unwrap_or_default()
        })
    }

    fn command_line(pid: u32) -> Option<String> {
        use windows_sys::Wdk::System::Threading::{
            NtQueryInformationProcess, ProcessCommandLineInformation,
        };
        use windows_sys::Win32::Foundation::{CloseHandle, UNICODE_STRING};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        // SAFETY: the handle is checked before use and closed after.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut size = 0u32;
            NtQueryInformationProcess(
                process,
                ProcessCommandLineInformation,
                std::ptr::null_mut(),
                0,
                &mut size,
            );
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let status = if size == 0 {
                -1
            } else {
                NtQueryInformationProcess(
                    process,
                    ProcessCommandLineInformation,
                    buffer.as_mut_ptr().cast(),
                    size,
                    &mut size,
                )
            };
            CloseHandle(process);
            if status != 0 {
                return None;
            }
            let text = &*buffer.as_ptr().cast::<UNICODE_STRING>();
            if text.Buffer.is_null() {
                return None;
            }
            let chars = std::slice::from_raw_parts(text.Buffer, usize::from(text.Length) / 2);
            Some(String::from_utf16_lossy(chars))
        }
    }
}

#[cfg(target_os = "macos")]
mod processes {
    use std::mem::{MaybeUninit, size_of};

    use libc::{c_int, pid_t};

    pub fn all() -> Vec<pid_t> {
        // SAFETY: a null buffer asks for the count; the second call fills at most the buffer.
        unsafe {
            let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
            if count <= 0 {
                return Vec::new();
            }
            let mut pids: Vec<pid_t> = vec![0; count as usize + 64];
            let bytes = (pids.len() * size_of::<pid_t>()) as c_int;
            let filled = libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes);
            pids.truncate(filled.max(0) as usize);
            pids
        }
    }

    fn parent(pid: pid_t) -> Option<pid_t> {
        let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
        let size = size_of::<libc::proc_bsdinfo>() as c_int;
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
        if written != size {
            return None;
        }
        // SAFETY: the whole struct was written.
        Some(unsafe { info.assume_init() }.pbi_ppid as pid_t)
    }

    pub fn descends(pid: pid_t, ancestor: pid_t) -> bool {
        let mut current = pid;
        for _ in 0..64 {
            match parent(current) {
                Some(parent) if parent == ancestor => return true,
                Some(parent) if parent > 1 => current = parent,
                _ => return false,
            }
        }
        false
    }

    pub fn matches_agent(pid: pid_t, names: &[String]) -> bool {
        let Some(path) = executable(pid) else {
            return false;
        };
        super::matches_agent_program(&path, names, || arguments(pid))
    }

    fn executable(pid: pid_t) -> Option<String> {
        let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the buffer outlives the call and its size is passed along.
        let len = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
        if len <= 0 {
            return None;
        }
        path.truncate(len as usize);
        String::from_utf8(path).ok()
    }

    fn arguments(pid: pid_t) -> String {
        let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
        let mut size: libc::size_t = 0;
        // SAFETY: first call asks for size, second fills at most `size` bytes.
        unsafe {
            if libc::sysctl(
                mib.as_mut_ptr(),
                3,
                std::ptr::null_mut(),
                &mut size,
                std::ptr::null_mut(),
                0,
            ) != 0
            {
                return String::new();
            }
            let mut buffer = vec![0u8; size];
            if libc::sysctl(
                mib.as_mut_ptr(),
                3,
                buffer.as_mut_ptr().cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            ) != 0
            {
                return String::new();
            }
            buffer.truncate(size);
            String::from_utf8_lossy(&buffer).replace('\0', " ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_claude_and_agy_processes_independently() {
        let claude = vec!["claude".to_string()];
        let agy = vec!["agy".to_string()];
        let no_arguments = || -> String { panic!("asked for arguments of non-Node program") };

        assert!(matches_agent_program(
            r"C:\Users\me\.local\bin\claude.exe",
            &claude,
            no_arguments
        ));
        assert!(!matches_agent_program(
            r"C:\Users\me\.local\bin\claude.exe",
            &agy,
            no_arguments
        ));
        assert!(matches_agent_program(
            "/Users/me/.local/bin/agy",
            &agy,
            no_arguments
        ));
        assert!(!matches_agent_program(
            "/Users/me/.local/bin/agy",
            &claude,
            no_arguments
        ));
        assert!(!matches_agent_program(
            r"C:\Tools\claude-helper.exe",
            &claude,
            no_arguments
        ));
        let npm = || {
            r#""C:\Program Files\nodejs\node.exe" C:\Users\me\AppData\Roaming\npm\node_modules\@anthropic-ai\claude-code\cli.js"#.to_string()
        };
        assert!(matches_agent_program(
            r"C:\Program Files\nodejs\node.exe",
            &claude,
            npm
        ));
        assert!(!matches_agent_program(
            r"C:\Program Files\nodejs\node.exe",
            &agy,
            || panic!("agy should not inspect node arguments")
        ));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_process_descends_from_its_parent() {
        let me = std::process::id() as libc::pid_t;
        // SAFETY: reads this process's parent id.
        let parent = unsafe { libc::getppid() };
        assert!(processes::descends(me, parent));
        assert!(!processes::descends(parent, me));
        assert!(!processes::matches_agent(me, &["claude".into()]));
    }
}
