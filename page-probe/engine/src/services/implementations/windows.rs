use super::{
    isolation::{HOST, load},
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
        Foundation::{E_POINTER, HWND, RECT},
        System::Com::{IStream, STREAM_SEEK_END, STREAM_SEEK_SET},
        UI::Shell::SHCreateMemStream,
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
    let inner = Rc::new(WindowsPage {
        directory,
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
                    .inspect_err(|err|println!("setup failure {err:?}")).is_err()
            {
                fail(&page);
            }
            Ok(())
        }));
    let options: ICoreWebView2EnvironmentOptions = CoreWebView2EnvironmentOptions::default().into();
    unsafe {
        options.SetAdditionalBrowserArguments(&HSTRING::from("--disable-background-networking --disable-quic --force-webrtc-ip-handling-policy=disable_non_proxied_udp --host-resolver-rules=\"MAP * ~NOTFOUND\"")).map_err(|_|"Cannot configure WebView2")?;
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(inner.directory.path().as_os_str()),
            &options,
            &ready,
        )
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
                    .and_then(|_| configure(&page, &env, controller.ok_or(E_POINTER)?))
                    .inspect_err(|err|println!("setup failure {err:?}")).is_err()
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
        modern.CreateCoreWebView2ControllerWithOptions(HWND(hwnd as *mut _), &options, &created)
    }
}

fn configure(
    page: &Rc<WindowsPage>,
    env: &ICoreWebView2Environment,
    c: ICoreWebView2Controller,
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
        println!("settings ready");protect(&web, env)?;println!("policy ready");
        bind(&web, page)?;
        c.SetBounds(page.bounds.get())?;
        println!("navigating");web.NavigateToString(&HSTRING::from(HOST))?;
        *page.controller.borrow_mut() = Some(c);
        Ok(())
    }
}

fn protect(web: &ICoreWebView2, env: &ICoreWebView2Environment) -> WinResult<()> {
    let mut token = 0;
    let first = std::cell::Cell::new(true);
    unsafe {
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                let args = args.ok_or(E_POINTER)?;
                let mut url = PWSTR::null();
                args.Uri(&mut url)?;
                let uri = take_pwstr(url);
                println!("main {}",uri.chars().take(35).collect::<String>());
                args.SetCancel(!(first.replace(false) && (uri == "about:blank" || uri.starts_with("data:text/html"))))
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
                    args.SetResponse(&deny)?;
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
                    println!("navigation failed");fail(&page);
                    return Ok(());
                }
                let web = web.ok_or(E_POINTER)?;
                page.loaded.set(true);
                for message in page.pending.take() {
                    web.PostWebMessageAsJson(&HSTRING::from(message))?;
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
                    receive(&take_pwstr(value), &page.tx);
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
            .map_err(|_| "Page unavailable")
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
    page.inner.bounds.set(bounds);
    page.inner.live.set(interactive);
    if let Some(ctrl) = page.inner.controller.borrow().as_ref() {
        unsafe {
            let _ = ctrl.SetBounds(bounds);
            let _ = ctrl.SetIsVisible(interactive);
        }
    }
}
pub(super) fn hide(page: &NativePage) {
    page.inner.live.set(false);
    if let Some(ctrl) = page.inner.controller.borrow().as_ref() {
        unsafe {
            let _ = ctrl.SetIsVisible(false);
        }
    }
}
pub(super) fn close(page: &mut NativePage) {
    if let Some(ctrl) = page.inner.controller.take() {
        unsafe {
            let _ = ctrl.Close();
        }
    }
}
pub(super) fn snapshot(page: &NativePage) {
    let Some(ctrl) = page.inner.controller.borrow().clone() else {
        return;
    };
    if !page.inner.loaded.get() || page.inner.capturing.replace(true) {
        return;
    }
    if capture(&page.inner, ctrl).is_err() {
        page.inner.capturing.set(false)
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
            result?;
            let mut size = 0;
            bytes.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
            if !(1..=16 * 1024 * 1024).contains(&size) {
                return Ok(());
            }
            bytes.Seek(0, STREAM_SEEK_SET, None)?;
            let mut buf = vec![0u8; size as usize];
            let mut read = 0;
            bytes
                .Read(buf.as_mut_ptr().cast(), size as u32, Some(&mut read))
                .ok()?;
            if u64::from(read) == size {
                let _ = page.tx.try_send(PageNotice::Snapshot(buf.into()));
            }
            Ok(())
        }));
        ctrl.CoreWebView2()?.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &handler,
        )
    }
}
