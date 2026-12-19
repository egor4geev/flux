#[cfg(target_os = "macos")]
use crate::app::model::system_shortcuts::WindowServer;

#[cfg(target_os = "macos")]
pub(in crate::app::model::system_shortcuts) fn window_server() -> Option<&'static WindowServer> {
    static SERVER: std::sync::OnceLock<Option<WindowServer>> = std::sync::OnceLock::new();
    SERVER.get_or_init(load_window_server).as_ref()
}

#[cfg(target_os = "macos")]
fn load_window_server() -> Option<WindowServer> {
    use std::ffi::{CStr, c_void};
    type IsEnabled = unsafe extern "C" fn(std::ffi::c_int) -> bool;
    type SetEnabled = unsafe extern "C" fn(std::ffi::c_int, bool) -> std::ffi::c_int;
    type Value =
        unsafe extern "C" fn(std::ffi::c_int, *mut u16, *mut u16, *mut u64) -> std::ffi::c_int;
    let path = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";
    // SAFETY: a system framework, loaded once and never unloaded.
    let handle = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_LAZY) };
    if handle.is_null() {
        return None;
    }
    let symbol = |name: &CStr| -> Option<*mut c_void> {
        // SAFETY: `handle` is a loaded library, `name` a C string.
        let pointer = unsafe { libc::dlsym(handle, name.as_ptr()) };
        (!pointer.is_null()).then_some(pointer)
    };
    let (is_enabled, set_enabled, value) = (
        symbol(c"CGSIsSymbolicHotKeyEnabled")?,
        symbol(c"CGSSetSymbolicHotKeyEnabled")?,
        symbol(c"CGSGetSymbolicHotKeyValue")?,
    );
    // SAFETY: the symbols are these functions, with these signatures.
    unsafe {
        Some(WindowServer {
            is_enabled: std::mem::transmute::<*mut c_void, IsEnabled>(is_enabled),
            set_enabled: std::mem::transmute::<*mut c_void, SetEnabled>(set_enabled),
            value: std::mem::transmute::<*mut c_void, Value>(value),
        })
    }
}
