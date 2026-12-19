/// The window server's functions for its shortcuts (SkyLight, a private framework: looked up at
/// run time, absent ones leave the shortcut as it is).
#[cfg(target_os = "macos")]
pub(in crate::app::model::system_shortcuts) struct WindowServer {
    pub(in crate::app::model::system_shortcuts) is_enabled:
        unsafe extern "C" fn(std::ffi::c_int) -> bool,
    pub(in crate::app::model::system_shortcuts) set_enabled:
        unsafe extern "C" fn(std::ffi::c_int, bool) -> std::ffi::c_int,
    pub(in crate::app::model::system_shortcuts) value:
        unsafe extern "C" fn(std::ffi::c_int, *mut u16, *mut u16, *mut u64) -> std::ffi::c_int,
}
