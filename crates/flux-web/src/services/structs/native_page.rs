/// One main-thread system page. Dropping it detaches the native view and closes its mailbox.
pub struct NativePage {
    #[cfg(target_os = "macos")]
    pub(in crate::services) handle: std::ptr::NonNull<std::ffi::c_void>,
    #[cfg(windows)]
    pub(in crate::services) inner: std::rc::Rc<crate::services::structs::windows_page::WindowsPage>,
    pub(in crate::services) thread: std::marker::PhantomData<std::rc::Rc<()>>,
}
