//! Free disk space queries for resource budgets (e.g. gating `git worktree` creation).

use std::path::Path;

/// Returns free bytes available to the current user on the volume containing `path` (or its
/// nearest existing ancestor), or `None` if the query fails.
pub fn free_disk_bytes(path: &Path) -> Option<u64> {
    let target = path.ancestors().find(|p| p.exists())?;
    free_disk_bytes_impl(target)
}

#[cfg(unix)]
fn free_disk_bytes_impl(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c_path` is a valid NUL-terminated path and `stat` is valid writable memory.
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    let block_size = if stat.f_frsize > 0 {
        stat.f_frsize as u64
    } else {
        stat.f_bsize as u64
    };
    // Cast through `u64` because `f_bavail` is `u32` on macOS and `u64` on 64-bit Linux.
    #[allow(clippy::unnecessary_cast)]
    let avail_blocks = stat.f_bavail as u64;
    Some(avail_blocks.saturating_mul(block_size))
}

#[cfg(windows)]
fn free_disk_bytes_impl(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_for_caller: u64 = 0;
    // SAFETY: `wide` is NUL-terminated UTF-16 and `free_for_caller` is valid writable memory.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_for_caller,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free_for_caller)
}

#[cfg(not(any(unix, windows)))]
fn free_disk_bytes_impl(_path: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_positive_free_space_for_temp_dir_and_nonexistent_child() {
        let tmp = std::env::temp_dir();
        let bytes = free_disk_bytes(&tmp).expect("temp dir volume should report free space");
        assert!(bytes > 0);

        let missing = tmp.join("flux-nonexistent-subdir-check/nested");
        let missing_bytes = free_disk_bytes(&missing).expect("ancestor volume should report space");
        assert!(missing_bytes > 0);
    }
}
