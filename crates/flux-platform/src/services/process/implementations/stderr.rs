use std::fs::File;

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
