#[cfg(target_os = "macos")]
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(target_os = "macos")]
use crate::app::services::leftovers::CoalitionInfo;
use crate::app::services::leftovers::Leftover;

/// `proc_pidinfo` flavor `PROC_PIDCOALITIONINFO` (`sys/proc_info.h` of xnu, not in the SDK's
/// headers): the ids of the coalitions the process belongs to, by coalition type.
#[cfg(target_os = "macos")]
const PROC_PIDCOALITIONINFO: libc::c_int = 20;

/// The jetsam coalition: the one LaunchServices tracks an app by (`lsappinfo` prints it).
#[cfg(target_os = "macos")]
pub(in crate::app::services::leftovers) fn coalition_of(pid: libc::c_int) -> Option<u64> {
    let mut info = CoalitionInfo::default();
    let size = size_of::<CoalitionInfo>() as libc::c_int;
    // SAFETY: the kernel writes at most `size` bytes into `info`, which lives through the call.
    let written =
        unsafe { libc::proc_pidinfo(pid, PROC_PIDCOALITIONINFO, 0, (&raw mut info).cast(), size) };
    (written == size && info.ids[1] != 0).then_some(info.ids[1])
}

/// Every pid of the system.
#[cfg(target_os = "macos")]
pub(in crate::app::services::leftovers) fn all_pids() -> Vec<libc::c_int> {
    // SAFETY: a null buffer asks for the count only.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    let Ok(count) = usize::try_from(count) else {
        return Vec::new();
    };
    // Room for processes started in the meantime.
    let mut pids = vec![0 as libc::c_int; count + 64];
    let size = (pids.len() * size_of::<libc::c_int>()) as libc::c_int;
    // SAFETY: the buffer outlives the call and its size in bytes is passed along.
    let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size) };
    pids.truncate(usize::try_from(count).unwrap_or(0));
    pids
}

/// The process as a [`Leftover`], with its parent's pid.
#[cfg(target_os = "macos")]
pub(in crate::app::services::leftovers) fn info(pid: libc::c_int) -> Option<(Leftover, u32)> {
    use std::ffi::CStr;
    use std::mem::MaybeUninit;

    let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: the kernel fills at most `size` bytes of `info`, which lives through the call.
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
    let info = unsafe { info.assume_init() };
    let text = |chars: &[libc::c_char]| {
        // SAFETY: `c_char` and `u8` have the same size and layout.
        let bytes = unsafe { std::slice::from_raw_parts(chars.as_ptr().cast::<u8>(), chars.len()) };
        CStr::from_bytes_until_nul(bytes)
            .ok()
            .and_then(|name| name.to_str().ok())
            .unwrap_or_default()
            .to_string()
    };
    let name = Some(text(&info.pbi_name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| text(&info.pbi_comm));
    Some((
        Leftover {
            pid,
            name,
            started: (info.pbi_start_tvsec, info.pbi_start_tvusec),
        },
        info.pbi_ppid,
    ))
}

/// When the process started.
#[cfg(target_os = "macos")]
pub fn started(pid: libc::c_int) -> Option<SystemTime> {
    let (seconds, micros) = info(pid)?.0.started;
    Some(UNIX_EPOCH + Duration::from_secs(seconds) + Duration::from_micros(micros))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn a_process_started_before_now() {
        let me = started(std::process::id() as i32).unwrap();
        assert!(me <= SystemTime::now());
        assert!(me.elapsed().unwrap() < Duration::from_secs(24 * 3600));
        assert_eq!(started(-1), None);
    }

    #[test]
    fn a_process_belongs_to_a_coalition() {
        let me = std::process::id() as i32;
        assert!(coalition_of(me).is_some());
        let (me, parent) = info(me).unwrap();
        assert!(!me.name.is_empty());
        assert!(parent > 0);
    }
}
