use std::ffi::{CStr, c_char};

use objc::runtime::{Object, YES};
use objc::{class, msg_send, sel, sel_impl};

use crate::welcome::ui::guide::{Rect, Size};

/// The screen with this display id (`NSScreenNumber`), else the main one.
///
/// SAFETY: on the main thread.
unsafe fn screen(display: Option<u32>) -> *mut Object {
    unsafe {
        if let Some(display) = display {
            let screens: *mut Object = msg_send![class!(NSScreen), screens];
            let count: usize = msg_send![screens, count];
            let key: *mut Object =
                msg_send![class!(NSString), stringWithUTF8String: c"NSScreenNumber".as_ptr()];
            for index in 0..count {
                let screen: *mut Object = msg_send![screens, objectAtIndex: index];
                let description: *mut Object = msg_send![screen, deviceDescription];
                let number: *mut Object = msg_send![description, objectForKey: key];
                if number.is_null() {
                    continue;
                }
                let id: u32 = msg_send![number, unsignedIntValue];
                if id == display {
                    return screen;
                }
            }
        }
        msg_send![class!(NSScreen), mainScreen]
    }
}

/// The free part of a screen (without the menu bar and the Dock) from the screen's top left
/// corner, in points: x, y, width, height.
pub fn visible_frame(display: Option<u32>) -> Option<(f64, f64, f64, f64)> {
    // SAFETY: AppKit's screens and their frames, on the main thread; a nil screen is checked.
    unsafe {
        let screen = screen(display);
        if screen.is_null() {
            return None;
        }
        let frame: Rect = msg_send![screen, frame];
        let visible: Rect = msg_send![screen, visibleFrame];
        // AppKit counts from the bottom left corner, y going up.
        let x = visible.origin.x - frame.origin.x;
        let y = (frame.origin.y + frame.size.height) - (visible.origin.y + visible.size.height);
        Some((x, y, visible.size.width, visible.size.height))
    }
}

/// The app's window with this title: its content becomes `width` × `height` points, its middle
/// stays where it was, and it stays within its screen's free part.
pub fn resize_centered(title: &str, width: f32, height: f32) {
    // SAFETY: AppKit's own windows, their titles and frames, on the main thread; nil and null
    // results are checked.
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut Object = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        for index in 0..count {
            let window: *mut Object = msg_send![windows, objectAtIndex: index];
            let name: *mut Object = msg_send![window, title];
            if name.is_null() {
                continue;
            }
            let utf8: *const c_char = msg_send![name, UTF8String];
            if utf8.is_null() || CStr::from_ptr(utf8).to_str() != Ok(title) {
                continue;
            }
            let frame: Rect = msg_send![window, frame];
            let content: Rect = msg_send![window, contentRectForFrameRect: frame];
            let wanted = Rect {
                origin: content.origin,
                size: Size {
                    width: f64::from(width),
                    height: f64::from(height),
                },
            };
            let mut next: Rect = msg_send![window, frameRectForContentRect: wanted];
            next.origin.x = frame.origin.x + (frame.size.width - next.size.width) / 2.;
            next.origin.y = frame.origin.y + (frame.size.height - next.size.height) / 2.;
            let screen: *mut Object = msg_send![window, screen];
            if !screen.is_null() {
                let room: Rect = msg_send![screen, visibleFrame];
                let right = room.origin.x + room.size.width - next.size.width;
                let top = room.origin.y + room.size.height - next.size.height;
                next.origin.x = next.origin.x.min(right).max(room.origin.x);
                next.origin.y = next.origin.y.min(top).max(room.origin.y);
            }
            let _: () = msg_send![window, setFrame: next display: YES];
            return;
        }
    }
}
