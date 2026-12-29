use super::{
    isolation::{host, load, resource_path},
    native_page::receive,
};
use crate::{
    Command, Document, NativePage, PageNotice, services::structs::windows_page::WindowsPage,
};
use async_channel::Sender;
use std::rc::Rc;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        Foundation::{E_POINTER, HWND, LPARAM, RECT, WPARAM},
        System::Com::{IStream, STREAM_SEEK_END, STREAM_SEEK_SET},
        UI::{
            Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_MENU},
            Shell::SHCreateMemStream,
            WindowsAndMessaging::{IsChild, PostMessageW, WM_KEYDOWN, WM_SYSKEYDOWN},
        },
    },
    core::{HSTRING, Interface, PCWSTR, PWSTR, Result as WinResult},
};

fn fail(page: &WindowsPage) {
    let _ = page.tx.try_send(PageNotice::Terminated);
}

pub(super) fn mount(
    hwnd: isize,
    doc: &Document,
    tx: Sender<PageNotice>,
) -> std::result::Result<NativePage, &'static str> {
    let directory = tempfile::Builder::new()
        .prefix("flux-board-")
        .tempdir()
        .map_err(|_| "No private WebView2 directory")?;
    let user_data = HSTRING::from(directory.path().as_os_str());
    // Own the clipping window. Never modify a Chromium-owned child HWND.
    let host = unsafe {
        use windows::Win32::UI::WindowsAndMessaging::*;
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            windows::core::w!("STATIC"),
            PCWSTR::null(),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            1,
            1,
            Some(HWND(hwnd as *mut _)),
            None,
            None,
            None,
        )
    }
    .map_err(|_| "Cannot create board host")?;
    let inner = Rc::new(WindowsPage {
        host,
        overlay: Default::default(),
        preview: doc.preview().is_some(),
        resources: Default::default(),
        next_resource: Default::default(),
        hwnd,
        directory: Some(directory),
        tx,
        pending: std::cell::RefCell::new(vec![
            load(doc),
            Command::Data { data: doc.data() }.encode()?,
        ]),
        controller: Default::default(),
        bounds: Default::default(),
        live: Default::default(),
        loaded: Default::default(),
        capturing: Default::default(),
    });
    let weak = Rc::downgrade(&inner);
    let ready =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, env| {
            if let Some(page) = weak.upgrade()
                && result
                    .and_then(|_| create_controller(&page, env.ok_or(E_POINTER)?, hwnd))
                    .is_err()
            {
                fail(&page);
            }
            Ok(())
        }));
    let options: ICoreWebView2EnvironmentOptions = CoreWebView2EnvironmentOptions::default().into();
    unsafe {
        options.SetAdditionalBrowserArguments(&HSTRING::from("--disable-background-networking --disable-quic --force-webrtc-ip-handling-policy=disable_non_proxied_udp --host-resolver-rules=\"MAP * ~NOTFOUND\"")).map_err(|_|"Cannot configure WebView2")?;
        CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &user_data, &options, &ready)
            .map_err(|_| "WebView2 is unavailable")?;
    }
    Ok(NativePage {
        inner,
        thread: std::marker::PhantomData,
    })
}

fn create_controller(
    page: &Rc<WindowsPage>,
    env: ICoreWebView2Environment,
    hwnd: isize,
) -> WinResult<()> {
    let modern: ICoreWebView2Environment10 = env.cast()?;
    let weak = Rc::downgrade(page);
    let created = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |result, controller| {
            if let Some(page) = weak.upgrade() {
                if result
                    .and_then(|_| configure(&page, &env, controller.ok_or(E_POINTER)?, hwnd))
                    .is_err()
                {
                    fail(&page);
                }
            } else if let Some(c) = controller {
                unsafe {
                    let _ = c.Close();
                }
            }
            Ok(())
        },
    ));
    unsafe {
        let options = modern.CreateCoreWebView2ControllerOptions()?;
        options.SetIsInPrivateModeEnabled(true)?;
        modern.CreateCoreWebView2ControllerWithOptions(page.host, &options, &created)
    }
}

fn configure(
    page: &Rc<WindowsPage>,
    env: &ICoreWebView2Environment,
    c: ICoreWebView2Controller,
    hwnd: isize,
) -> WinResult<()> {
    unsafe {
        c.SetIsVisible(false)?;
        c.cast::<ICoreWebView2Controller4>()?
            .SetAllowExternalDrop(false)?;
        let web = c.CoreWebView2()?;
        let settings = web.Settings()?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        settings
            .cast::<ICoreWebView2Settings3>()?
            .SetAreBrowserAcceleratorKeysEnabled(false)?;
        let forms: ICoreWebView2Settings4 = settings.cast()?;
        forms.SetIsGeneralAutofillEnabled(false)?;
        forms.SetIsPasswordAutosaveEnabled(false)?;
        protect(&web, env, page)?;
        bind(&web, page)?;
        route_keys(&c, hwnd)?;
        c.SetBounds(local_bounds(page.bounds.get()))?;
        c.SetIsVisible(page.live.get())?;
        web.NavigateToString(&HSTRING::from(host(page.preview)))?;
        *page.controller.borrow_mut() = Some(c);
        Ok(())
    }
}

// A WebView2 accelerator callback is synchronous. Queue the original key on the parent
// instead of re-entering the controller while Chromium waits for this callback to return.
fn route_keys(controller: &ICoreWebView2Controller, hwnd: isize) -> WinResult<()> {
    let mut token = 0;
    unsafe {
        controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let args = args.ok_or(E_POINTER)?;
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                args.KeyEventKind(&mut kind)?;
                let msg = match kind {
                    COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN => WM_KEYDOWN,
                    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN => WM_SYSKEYDOWN,
                    _ => return Ok(()),
                };
                let mut key = 0;
                args.VirtualKey(&mut key)?;
                let ctrl = GetKeyState(VK_CONTROL.0.into()) < 0;
                let alt = GetKeyState(VK_MENU.0.into()) < 0;
                if ctrl && !alt && matches!(key, 0x43 | 0x56 | 0x58) {
                    return args.SetHandled(true);
                }
                // Esc, Alt+D and application shortcuts. Do not steal AltGr while typing.
                if key == 0x1b
                    || (alt && !ctrl && key == 0x44)
                    || (ctrl && !alt && matches!(key, 0x50 | 0x57 | 0x53 | 0x4f | 0x4b | 0xbc))
                {
                    let mut lparam = 0;
                    args.KeyEventLParam(&mut lparam)?;
                    args.SetHandled(true)?;
                    PostMessageW(
                        Some(HWND(hwnd as *mut _)),
                        msg,
                        WPARAM(key as usize),
                        LPARAM(lparam as isize),
                    )?;
                }
                Ok(())
            })),
            &mut token,
        )
    }
}

fn protect(
    web: &ICoreWebView2,
    env: &ICoreWebView2Environment,
    page: &Rc<WindowsPage>,
) -> WinResult<()> {
    let mut token = 0;
    let first = std::cell::Cell::new(true);
    unsafe {
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                let args = args.ok_or(E_POINTER)?;
                let mut url = PWSTR::null();
                args.Uri(&mut url)?;
                let uri = take_pwstr(url);
                args.SetCancel(
                    !(first.replace(false)
                        && (uri == "about:blank"
                            || uri.starts_with("data:text/html;charset=utf-8;base64,"))),
                )
            })),
            &mut token,
        )?;
        web.add_FrameNavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                let args = args.ok_or(E_POINTER)?;
                let mut url = PWSTR::null();
                args.Uri(&mut url)?;
                args.SetCancel(!matches!(
                    take_pwstr(url).as_str(),
                    "about:srcdoc" | "about:blank"
                ))
            })),
            &mut token,
        )?;
        web.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                args.ok_or(E_POINTER)?.SetHandled(true)
            })),
            &mut token,
        )?;
        web.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                args.ok_or(E_POINTER)?
                    .SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)
            })),
            &mut token,
        )?;
        web.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(|_, args| {
                args.ok_or(E_POINTER)?.SetCancel(true)
            })),
            &mut token,
        )?;
        web.cast::<ICoreWebView2_18>()?
            .add_LaunchingExternalUriScheme(
                &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
                    args.ok_or(E_POINTER)?.SetCancel(true)
                })),
                &mut token,
            )?;
        let deny = env.CreateWebResourceResponse(
            None::<&IStream>,
            403,
            &HSTRING::from("Forbidden"),
            &HSTRING::new(),
        )?;
        web.AddWebResourceRequestedFilter(
            &HSTRING::from("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;
        let weak = Rc::downgrade(page);
        let environment = env.clone();
        web.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let args = args.ok_or(E_POINTER)?;
                let mut url = PWSTR::null();
                args.Request()?.Uri(&mut url)?;
                let uri = take_pwstr(url);
                if !matches!(uri.as_str(), "about:blank" | "about:srcdoc")
                    && !uri.starts_with("data:")
                    && !uri.starts_with("blob:null/")
                {
                    // Fail closed even if an asynchronous handler exits early.
                    args.SetResponse(&deny)?;
                    if let Some(page) = weak.upgrade()
                        && page.preview
                        && let Some(path) = resource_path(&uri)
                    {
                        request_local(&page, &environment, &args, path)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

fn bind(web: &ICoreWebView2, page: &Rc<WindowsPage>) -> WinResult<()> {
    let mut token = 0;
    let weak = Rc::downgrade(page);
    unsafe {
        web.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |web, args| {
                let Some(page) = weak.upgrade() else {
                    return Ok(());
                };
                if page.loaded.get() {
                    return Ok(());
                }
                let mut success = windows::core::BOOL::default();
                args.ok_or(E_POINTER)?.IsSuccess(&mut success)?;
                if !success.as_bool() {
                    fail(&page);
                    return Ok(());
                }
                let web = web.ok_or(E_POINTER)?;
                page.loaded.set(true);
                for message in page.pending.take() {
                    if web.PostWebMessageAsJson(&HSTRING::from(message)).is_err() {
                        fail(&page);
                        break;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        let weak = Rc::downgrade(page);
        web.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(page) = weak.upgrade() {
                    let mut value = PWSTR::null();
                    args.ok_or(E_POINTER)?
                        .TryGetWebMessageAsString(&mut value)?;
                    // Free the COM string even if it exceeds the bridge limit.
                    let _owned = CoTaskMemPWSTR::from(value);
                    if !value.is_null()
                        && value.len() <= 4096
                        && let Ok(message) = value.to_string()
                    {
                        receive(&message, &page.tx);
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        let weak = Rc::downgrade(page);
        web.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                if let Some(page) = weak.upgrade() {
                    fail(&page);
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

pub(super) fn send(page: &NativePage, text: &str) -> std::result::Result<(), &'static str> {
    if !page.inner.loaded.get() {
        let mut pending = page.inner.pending.borrow_mut();
        if pending.len() >= 32 {
            return Err("Page is still starting");
        }
        pending.push(text.into());
        return Ok(());
    }
    let ctrl = page.inner.controller.borrow();
    unsafe {
        ctrl.as_ref()
            .ok_or("Missing controller")?
            .CoreWebView2()
            .and_then(|web| web.PostWebMessageAsJson(&HSTRING::from(text)))
            .map_err(|_| {
                fail(&page.inner);
                "Page unavailable"
            })
    }
}

fn local_bounds(b: RECT) -> RECT {
    RECT {
        left: 0,
        top: 0,
        right: b.right - b.left,
        bottom: b.bottom - b.top,
    }
}

pub(super) fn overlay(page: &NativePage, rects: &[[f32; 4]]) {
    let areas: Vec<_> = rects
        .iter()
        .map(|&[x, y, w, h]| RECT {
            left: x.floor() as i32,
            top: y.floor() as i32,
            right: (x + w).ceil() as i32,
            bottom: (y + h).ceil() as i32,
        })
        .collect();
    if *page.inner.overlay.borrow() != areas {
        page.inner.overlay.replace(areas);
        clip_host(&page.inner);
    }
}

fn clip_host(page: &WindowsPage) {
    use windows::Win32::Graphics::Gdi::*;
    let b = page.bounds.get();
    let areas = page.overlay.borrow().clone();
    // The system owns the resulting region after a successful SetWindowRgn.
    unsafe {
        if areas.is_empty() {
            SetWindowRgn(page.host, None, true);
            return;
        }
        let full = CreateRectRgn(0, 0, b.right - b.left, b.bottom - b.top);
        let clipped = areas.into_iter().all(|c| {
            let excluded = CreateRectRgn(
                c.left - b.left,
                c.top - b.top,
                c.right - b.left,
                c.bottom - b.top,
            );
            let kind = CombineRgn(Some(full), Some(full), Some(excluded), RGN_DIFF);
            let _ = DeleteObject(excluded.into());
            kind.0 != 0
        });
        if !clipped || SetWindowRgn(page.host, Some(full), true) == 0 {
            let _ = DeleteObject(full.into());
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                page.host,
                windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
            );
        }
    }
}

pub(super) fn position(
    page: &NativePage,
    rect: [f32; 4],
    scale: f32,
    _radius: f32,
    interactive: bool,
) {
    let [x, y, w, h] = rect.map(|v| v * scale);
    let bounds = RECT {
        left: x.round() as i32,
        top: y.round() as i32,
        right: (x + w).round() as i32,
        bottom: (y + h).round() as i32,
    };
    let moved = page.inner.bounds.replace(bounds) != bounds;
    let was_live = page.inner.live.replace(interactive);
    if let Some(ctrl) = page.inner.controller.borrow().as_ref() {
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::*;
            if moved || was_live != interactive {
                let b = local_bounds(bounds);
                let _ = SetWindowPos(
                    page.inner.host,
                    None,
                    bounds.left,
                    bounds.top,
                    b.right,
                    b.bottom,
                    SWP_NOZORDER
                        | SWP_NOACTIVATE
                        | if interactive {
                            SWP_SHOWWINDOW
                        } else {
                            SWP_HIDEWINDOW
                        },
                );
                clip_host(&page.inner);
                let _ = ctrl.SetBounds(b);
                let _ = ctrl.SetIsVisible(interactive);
            }
        }
    }
    if was_live && !interactive {
        restore_focus(page.inner.hwnd);
    }
}
pub(super) fn hide(page: &NativePage) {
    let was_live = page.inner.live.replace(false);
    if let Some(ctrl) = page.inner.controller.borrow().as_ref() {
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::*;
            let _ = ctrl.SetIsVisible(false);
            let _ = ShowWindow(page.inner.host, SW_HIDE);
        }
    }
    if was_live {
        restore_focus(page.inner.hwnd);
    }
}
fn restore_focus(hwnd: isize) {
    unsafe {
        let parent = HWND(hwnd as *mut _);
        let focused = GetFocus();
        if !focused.is_invalid() && focused != parent && IsChild(parent, focused).as_bool() {
            let _ = SetFocus(Some(parent));
        }
    }
}
fn request_local(
    page: &WindowsPage,
    env: &ICoreWebView2Environment,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
    path: &str,
) -> WinResult<()> {
    use crate::services::structs::windows_resource::WindowsResource;
    if page.resources.borrow().len() >= 16 || page.next_resource.get() >= 1024 {
        return Ok(());
    }
    let id = page.next_resource.get() + 1;
    unsafe {
        let mut method = PWSTR::null();
        args.Request()?.Method(&mut method)?;
        if take_pwstr(method) != "GET" {
            return Ok(());
        }
        let deferral = args.GetDeferral()?;
        page.next_resource.set(id);
        if page
            .tx
            .try_send(PageNotice::Resource {
                id,
                path: path.to_owned(),
            })
            .is_err()
        {
            return deferral.Complete();
        }
        page.resources.borrow_mut().insert(
            id,
            WindowsResource {
                env: env.clone(),
                args: args.clone(),
                deferral,
            },
        );
    }
    Ok(())
}

pub(super) fn respond(page: &NativePage, id: u32, response: Option<&crate::PreviewResponse>) {
    let Some(pending) = page.inner.resources.borrow_mut().remove(&id) else {
        return;
    };
    unsafe {
        if let Some(r) = response {
            let headers = format!(
                "Content-Type: {}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff",
                r.media_type
            );
            if let Some(stream) = SHCreateMemStream(Some(&r.bytes))
                && let Ok(result) = pending.env.CreateWebResourceResponse(
                    &stream,
                    r.status.into(),
                    &HSTRING::from("Local"),
                    &HSTRING::from(headers),
                )
            {
                let _ = pending.args.SetResponse(&result);
            }
        }
        let _ = pending.deferral.Complete();
    }
}

pub(super) fn close(page: &mut NativePage) {
    for pending in page.inner.resources.take().into_values() {
        unsafe {
            let _ = pending.deferral.Complete();
        }
    }
    if let Some(ctrl) = page.inner.controller.take() {
        unsafe {
            let _ = ctrl.Close();
        }
    }
}
// Chromium can hold locks after Close. Move deletion off the window thread and
// retry while the browser releases the private directory of this one controller.
impl Drop for WindowsPage {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(self.host);
        }
        if let Some(directory) = self.directory.take() {
            let _ = std::thread::Builder::new()
                .name("board-cleanup".into())
                .spawn(move || {
                    for delay in [100, 250, 500, 1000, 2000, 4000] {
                        std::thread::sleep(std::time::Duration::from_millis(delay));
                        if std::fs::remove_dir_all(directory.path()).is_ok() {
                            break;
                        }
                    }
                });
        }
    }
}

pub(super) fn snapshot(page: &NativePage) {
    let inner = &page.inner;
    if inner.loaded.get()
        && !inner.capturing.get()
        && let Some(ctrl) = inner.controller.borrow().clone()
    {
        inner.capturing.set(true);
        if capture(inner, ctrl).is_ok() {
            return;
        }
        inner.capturing.set(false);
    }
    let _ = inner.tx.try_send(PageNotice::SnapshotFailed);
}

fn read_snapshot(stream: &IStream) -> WinResult<PageNotice> {
    unsafe {
        let mut size = 0;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
        if !(1..=16 * 1024 * 1024).contains(&size) {
            return Ok(PageNotice::SnapshotFailed);
        }
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut buf = vec![0u8; size as usize];
        let mut read = 0;
        stream
            .Read(buf.as_mut_ptr().cast(), size as u32, Some(&mut read))
            .ok()?;
        if u64::from(read) != size {
            return Ok(PageNotice::SnapshotFailed);
        }
        Ok(PageNotice::Snapshot(buf.into()))
    }
}

fn capture(page: &Rc<WindowsPage>, ctrl: ICoreWebView2Controller) -> WinResult<()> {
    let weak = Rc::downgrade(page);
    unsafe {
        let stream = SHCreateMemStream(None).ok_or(E_POINTER)?;
        let bytes = stream.clone();
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
            let Some(page) = weak.upgrade() else {
                return Ok(());
            };
            page.capturing.set(false);
            let notice = result
                .and_then(|_| read_snapshot(&bytes))
                .unwrap_or(PageNotice::SnapshotFailed);
            let _ = page.tx.try_send(notice);
            Ok(())
        }));
        ctrl.CoreWebView2()?.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &handler,
        )
    }
}
