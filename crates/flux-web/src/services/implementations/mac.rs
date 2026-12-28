use super::{
    isolation::{host, load, resource_path},
    native_page::receive,
};
use crate::{Command, Document, NativePage, PageNotice};
use async_channel::Sender;
use std::{ffi::c_void, ptr::NonNull};

unsafe extern "C" {
    fn flux_web_new(
        view: *mut c_void,
        context: *mut c_void,
        host: *const u8,
        len: usize,
        load: *const u8,
        n: usize,
        data: *const u8,
        m: usize,
    ) -> *mut c_void;
    fn flux_web_overlay(page: *mut c_void, rects: *const f32, count: usize);
    fn flux_web_position(page: *mut c_void, rect: *const f32, radius: f32, interactive: bool);
    fn flux_web_send(page: *mut c_void, data: *const u8, len: usize);
    fn flux_web_snapshot(page: *mut c_void);
    fn flux_web_respond(
        page: *mut c_void,
        id: u32,
        status: u16,
        mime: *const u8,
        mime_len: usize,
        bytes: *const u8,
        len: usize,
    );
    fn flux_web_hide(page: *mut c_void);
    fn flux_web_close(page: *mut c_void);
}

/// All native callbacks run on the main queue. Close clears the context before freeing it.
#[unsafe(no_mangle)]
unsafe extern "C" fn flux_web_receive(ctx: *mut c_void, kind: u32, data: *const u8, len: usize) {
    if ctx.is_null() {
        return;
    }
    // SAFETY: the retained native owner keeps this allocation alive through close.
    let tx = unsafe { &*ctx.cast::<Sender<PageNotice>>() };
    match kind {
        0 if !data.is_null() && len <= 8192 => {
            // SAFETY: NSData remains in scope until the callback returns.
            if let Ok(text) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(data, len) })
            {
                receive(text, tx);
            }
        }
        5 if !data.is_null() && len <= 4352 => {
            // SAFETY: the scheme handler owns the bytes throughout this callback.
            let bytes = unsafe { std::slice::from_raw_parts(data, len) };
            if let Ok(request) = std::str::from_utf8(bytes)
                && let Some((id, url)) = request.split_once(' ')
                && let Ok(id) = id.parse()
                && let Some(path) = resource_path(url)
            {
                let _ = tx.try_send(PageNotice::Resource {
                    id,
                    path: path.to_owned(),
                });
            }
        }
        1 if !data.is_null() && (1..=16 * 1024 * 1024).contains(&len) => {
            let png = unsafe { std::slice::from_raw_parts(data, len) };
            let _ = tx.try_send(PageNotice::Snapshot(png.into()));
        }
        1 | 4 => {
            let _ = tx.try_send(PageNotice::SnapshotFailed);
        }
        2 => {
            let _ = tx.try_send(PageNotice::Terminated);
        }
        3 => {
            drop(unsafe { Box::from_raw(ctx.cast::<Sender<PageNotice>>()) });
        }
        _ => {}
    }
}

pub(super) fn mount(
    view: NonNull<c_void>,
    doc: &Document,
    tx: Sender<PageNotice>,
) -> Result<NativePage, &'static str> {
    let source = load(doc);
    let host = host(doc.preview().is_some());
    let data = Command::Data { data: doc.data() }.encode()?;
    let ctx = Box::into_raw(Box::new(tx)).cast();
    // SAFETY: AppKit handle is borrowed during mount. Native code copies all three strings.
    let ptr = unsafe {
        flux_web_new(
            view.as_ptr(),
            ctx,
            host.as_ptr(),
            host.len(),
            source.as_ptr(),
            source.len(),
            data.as_ptr(),
            data.len(),
        )
    };
    let Some(handle) = NonNull::new(ptr) else {
        drop(unsafe { Box::from_raw(ctx.cast::<Sender<PageNotice>>()) });
        return Err("WebKit is unavailable");
    };
    Ok(NativePage {
        handle,
        thread: std::marker::PhantomData,
    })
}

pub(super) fn overlay(page: &NativePage, rects: &[[f32; 4]]) {
    // SAFETY: the main-thread call copies the input slice before returning.
    unsafe { flux_web_overlay(page.handle.as_ptr(), rects.as_ptr().cast(), rects.len()) }
}
pub(super) fn position(
    page: &NativePage,
    rect: [f32; 4],
    scale: f32,
    radius: f32,
    interactive: bool,
) {
    let rect = rect.map(|v| v * scale);
    unsafe {
        flux_web_position(
            page.handle.as_ptr(),
            rect.as_ptr(),
            radius * scale,
            interactive,
        )
    }
}
pub(super) fn send(page: &NativePage, data: &str) -> Result<(), &'static str> {
    unsafe { flux_web_send(page.handle.as_ptr(), data.as_ptr(), data.len()) }
    Ok(())
}
pub(super) fn snapshot(page: &NativePage) {
    unsafe { flux_web_snapshot(page.handle.as_ptr()) }
}
pub(super) fn hide(page: &NativePage) {
    unsafe { flux_web_hide(page.handle.as_ptr()) }
}
pub(super) fn close(page: &mut NativePage) {
    unsafe { flux_web_close(page.handle.as_ptr()) }
}

pub(super) fn respond(page: &NativePage, id: u32, response: Option<&crate::PreviewResponse>) {
    let (status, mime, bytes) = response
        .map(|r| (r.status, r.media_type.as_str(), r.bytes.as_slice()))
        .unwrap_or((502, "text/plain", &[]));
    // SAFETY: on the UI thread, WebKit receives copies of both byte slices.
    unsafe {
        flux_web_respond(
            page.handle.as_ptr(),
            id,
            status,
            mime.as_ptr(),
            mime.len(),
            bytes.as_ptr(),
            bytes.len(),
        )
    }
}
