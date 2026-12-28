use crate::PageNotice;
use std::cell::{Cell, RefCell};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller;
use windows::Win32::Foundation::RECT;

/// Owned by one UI window. Event handlers take only weak references to avoid COM cycles.
pub(crate) struct WindowsPage {
    pub(in crate::services) preview: bool,
    pub(in crate::services) next_resource: Cell<u32>,
    pub(in crate::services) resources:
        RefCell<std::collections::HashMap<u32, super::windows_resource::WindowsResource>>,
    pub(in crate::services) host: windows::Win32::Foundation::HWND,
    pub(in crate::services) overlay: RefCell<Vec<RECT>>,
    pub(in crate::services) hwnd: isize,
    pub(in crate::services) controller: RefCell<Option<ICoreWebView2Controller>>,
    pub(in crate::services) pending: RefCell<Vec<String>>,
    pub(in crate::services) tx: async_channel::Sender<PageNotice>,
    pub(in crate::services) bounds: Cell<RECT>,
    pub(in crate::services) live: Cell<bool>,
    pub(in crate::services) loaded: Cell<bool>,
    pub(in crate::services) capturing: Cell<bool>,
    pub(in crate::services) directory: Option<tempfile::TempDir>,
}
