use crate::app::services::scenario::{Point, Rect, headless};
use crate::base::components::TITLE_BAR_HEIGHT;

/// A pop-up window of gpui is a non-activating panel (`GPUIPanel`, an `NSPanel`): once it is the
/// key window, it gets the keys the user types even though another app is active — as Spotlight
/// does. In the background a scenario's panels never become key: `activate_window` (a question
/// before closing, a window brought forward) only orders them to the front, and the keys keep
/// going to the app the user works in.
#[allow(unexpected_cfgs)] // `sel!` of objc 0.2 checks a `cargo-clippy` feature.
pub(in crate::app::services::scenario) fn keep_panels_off_the_keyboard() {
    use std::os::raw::c_char;
    use std::sync::Once;

    use objc::runtime::{BOOL, Class, Imp, NO, Object, Sel};
    use objc::{sel, sel_impl};

    unsafe extern "C" {
        fn class_replaceMethod(
            class: *const Class,
            name: Sel,
            imp: Imp,
            types: *const c_char,
        ) -> Option<Imp>;
    }

    extern "C" fn cannot_become_key(_: &Object, _: Sel) -> BOOL {
        NO
    }

    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // gpui registers its classes when the program loads.
        let Some(panel) = Class::get("GPUIPanel") else {
            eprintln!("flux: scenario: no GPUIPanel class, the window may take the keyboard");
            return;
        };
        // SAFETY: `canBecomeKeyWindow` is a method of the class with this signature
        // (`- (BOOL)canBecomeKeyWindow`); only its implementation is replaced.
        unsafe {
            let imp =
                std::mem::transmute::<extern "C" fn(&Object, Sel) -> BOOL, Imp>(cannot_become_key);
            class_replaceMethod(panel, sel!(canBecomeKeyWindow), imp, c"B@:".as_ptr());
        }
    });
}

/// `click:x,y`: a left mouse down and up at `x, y` (points from the top left corner of the
/// visible window opened last), posted as [`post_mouse`] posts its events.
pub(in crate::app::services::scenario) fn post_click(x: f64, y: f64) -> bool {
    const LEFT_MOUSE_DOWN: usize = 1;
    const LEFT_MOUSE_UP: usize = 2;
    post_mouse(&[(LEFT_MOUSE_DOWN, x, y), (LEFT_MOUSE_UP, x, y)])
}

/// `app-terminate`: `terminate:` as macOS sends it for Quit in the Dock — from the run loop, not
/// from a task on the main dispatch queue (gpui's), where AppKit's wait for Flux's answer would stop
/// gpui.
#[allow(unexpected_cfgs)] // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature.
pub(in crate::app::services::scenario) fn request_terminate() {
    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};

    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let nil: *mut Object = std::ptr::null_mut();
        let _: () =
            msg_send![app, performSelector: sel!(terminate:) withObject: nil afterDelay: 0.0f64];
    }
}

/// In the background the scenario's panels let the mouse through to the windows under them: the
/// user's clicks and scrolls go to the app they work in instead of a window floating above it (a
/// scenario can't feed the mouse anyway; `click:` posts its clicks to Flux's own queue).
#[allow(unexpected_cfgs)] // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature.
pub(in crate::app::services::scenario) fn let_the_mouse_through() {
    use objc::runtime::{BOOL, Class, NO, Object, YES};
    use objc::{class, msg_send, sel, sel_impl};

    let Some(panel) = Class::get("GPUIPanel") else {
        return;
    };
    // SAFETY: plain AppKit calls on the app's own windows, on the main thread.
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut Object = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        for index in 0..count {
            let window: *mut Object = msg_send![windows, objectAtIndex: index];
            let is_panel: BOOL = msg_send![window, isKindOfClass: panel];
            if is_panel != NO {
                let _: () = msg_send![window, setIgnoresMouseEvents: YES];
                // Headless, the frames and the shots are Flux's own: the panel is transparent too,
                // so nothing of the scenario floats over the app the user works in.
                if headless() {
                    let _: () = msg_send![window, setAlphaValue: 0.0f64];
                }
            }
        }
    }
}

/// `click:`, `move:` and `drag:`: mouse events of these types (`NSEventType`) at these points (from
/// the top left corner of the visible window opened last), posted to the app's event queue
/// in order — AppKit hands them to the window by its number, as it does the window server's events,
/// so the window server and the background mode don't stand in the way. Over the header AppKit would
/// keep them for the system's title bar: there the view gets them itself, from the run loop too.
#[allow(unexpected_cfgs)] // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature.
pub(in crate::app::services::scenario) fn post_mouse(events: &[(usize, f64, f64)]) -> bool {
    use objc::runtime::{NO, Object};
    use objc::{class, msg_send, sel, sel_impl};

    // SAFETY: AppKit's own windows and events, on the main thread.
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let front = scenario_window();
        let Some((_, window)) = front else {
            return false;
        };
        let number: isize = msg_send![window, windowNumber];
        let view: *mut Object = msg_send![window, contentView];
        let frame: Rect = msg_send![view, frame];
        let nil: *mut Object = std::ptr::null_mut();
        for &(kind, x, y) in events {
            // AppKit's window coordinates start at the bottom left.
            let location = Point {
                x,
                y: frame.size.y - y,
            };
            let event: *mut Object = msg_send![class!(NSEvent),
                mouseEventWithType: kind
                location: location
                modifierFlags: 0usize
                timestamp: 0.0f64
                windowNumber: number
                context: nil
                eventNumber: 0isize
                clickCount: 1isize
                pressure: 1.0f32];
            let handler = match kind {
                _ if y >= f64::from(TITLE_BAR_HEIGHT) => None,
                1 => Some(sel!(mouseDown:)),
                2 => Some(sel!(mouseUp:)),
                3 => Some(sel!(rightMouseDown:)),
                4 => Some(sel!(rightMouseUp:)),
                5 => Some(sel!(mouseMoved:)),
                6 => Some(sel!(mouseDragged:)),
                _ => None,
            };
            let _: () = match handler {
                Some(handler) => {
                    // gpui's own view inside the window's content view.
                    let view: *mut Object = msg_send![view, hitTest: location];
                    msg_send![view, performSelector: handler withObject: event afterDelay: 0.0f64]
                }
                None => msg_send![app, postEvent: event atStart: NO],
            };
        }
    }
    true
}

#[allow(unexpected_cfgs)]
fn scenario_window() -> Option<(isize, *mut objc::runtime::Object)> {
    use objc::runtime::{NO, Object};
    use objc::{class, msg_send, sel, sel_impl};

    // SAFETY: this is called only by the macOS scenario runner on the main thread.
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut Object = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        // The window opened last: the one the steps go to. Not the one in front by `orderedIndex`
        // — in the background the panels don't come in front, and a window opened over another
        // (the welcome guide over the project, part 10.7) would lose its clicks to it.
        let mut front: Option<(isize, *mut Object)> = None;
        for index in 0..count {
            let window: *mut Object = msg_send![windows, objectAtIndex: index];
            let visible: objc::runtime::BOOL = msg_send![window, isVisible];
            let number: isize = msg_send![window, windowNumber];
            if visible != NO && front.is_none_or(|(best, _)| number > best) {
                front = Some((number, window));
            }
        }
        front
    }
}

/// Exercise AppKit's responder chain. The ordinary scenario typing path bypasses WebKit.
#[allow(unexpected_cfgs)]
pub(in crate::app::services::scenario) fn native_k() {
    use objc::runtime::{NO, Object};
    use objc::{class, msg_send, sel, sel_impl};
    let Some((number, window)) = scenario_window() else {
        return;
    };
    // SAFETY: events target this process's own window. Never activate it or type globally.
    unsafe {
        let target: *mut Object = msg_send![window, firstResponder];
        if let Some(target) = target.as_ref() {
            println!("NATIVE K -> {}", target.class().name());
        }
        let text: *mut Object = msg_send![class!(NSString), stringWithUTF8String:c"k".as_ptr()];
        let nil: *mut Object = std::ptr::null_mut();
        for kind in [10usize, 11] {
            let origin = Point { x: 0., y: 0. };
            let event: *mut Object = msg_send![class!(NSEvent),
                keyEventWithType: kind
                location: origin
                modifierFlags: 0usize
                timestamp: 0.0f64
                windowNumber: number
                context: nil
                characters: text
                charactersIgnoringModifiers: text
                isARepeat: NO
                keyCode: 40u16];
            let _: () = msg_send![window, sendEvent: event];
        }
    }
}
