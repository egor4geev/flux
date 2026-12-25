//! Following the system's light or dark appearance.

use gpui::App;

use crate::api::Appearance;
use crate::model::theme::{Themes, apply, chosen, followed_pair};
use crate::settings;

/// The system switched between light and dark (a window's appearance observer): a theme that
/// follows it changes.
pub fn system_appearance_changed(cx: &mut App) {
    apply(cx);
}

/// The appearance of the system now, read from its setting rather than from a window: on macOS a
/// window takes the appearance of the theme shown in it. On Windows gpui reads the system's mode
/// (Settings → Personalization → Colors), the one its windows' frames follow too.
pub fn system_appearance(cx: &App) -> Appearance {
    #[cfg(feature = "scenario")]
    if let Some(appearance) = scenario_appearance() {
        return appearance;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = cx;
        if appkit::system_is_dark() {
            Appearance::Dark
        } else {
            Appearance::Light
        }
    }
    #[cfg(not(target_os = "macos"))]
    match cx.window_appearance() {
        gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight => Appearance::Light,
        gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark => Appearance::Dark,
    }
}

/// `FLUX_SCENARIO_APPEARANCE=light|dark`: a scenario's macOS appearance, so a scenario checks a
/// theme that follows the system without touching the system.
#[cfg(feature = "scenario")]
fn scenario_appearance() -> Option<Appearance> {
    match std::env::var("FLUX_SCENARIO_APPEARANCE").ok()?.as_str() {
        "light" => Some(Appearance::Light),
        "dark" => Some(Appearance::Dark),
        _ => None,
    }
}

/// Settings → Appearance → Sync with OS: the theme follows the system (the light and the dark one
/// can be chosen apart, [`select_for`](crate::model::theme::implementations::theme_choice::select_for)).
/// The colors stay either way: turned on, it follows with the pair of the chosen theme
/// ([`followed_pair`]); turned off, the theme shown until now is the chosen one.
pub fn set_sync_with_os(on: bool, cx: &mut App) {
    let (light, dark) = followed_pair(cx);
    let theme = chosen(cx).to_string();
    settings::update_appearance(cx, |appearance| {
        if on {
            appearance.light_theme = Some(light);
            appearance.dark_theme = Some(dark);
        } else if appearance.sync_with_os {
            appearance.theme = Some(theme);
        }
        appearance.sync_with_os = on;
    });
    cx.default_global::<Themes>().preview = None;
    apply(cx);
}

/// The windows of Flux in AppKit: their appearance and the system's.
#[cfg(target_os = "macos")]
// `msg_send!` of objc 0.2 checks a `cargo-clippy` feature this crate doesn't declare.
#[allow(unexpected_cfgs)]
pub(in crate::model::theme) mod appkit {
    use std::ffi::{CStr, CString};
    use std::os::raw::c_char;
    use std::sync::Mutex;

    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};

    use super::Appearance;

    /// The appearance last given to the app: setting the same again would wake every window's
    /// appearance observer for nothing.
    static SET: Mutex<Option<Option<Appearance>>> = Mutex::new(None);

    fn ns_string(text: &str) -> *mut Object {
        let text = CString::new(text).expect("no NUL");
        // SAFETY: a class method of NSString with a NUL-terminated UTF-8 string; the result is
        // autoreleased.
        unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] }
    }

    /// The appearance of the app's windows and panels: Aqua, Dark Aqua, or — `None` — the
    /// system's. On the main thread.
    pub fn set_app_appearance(appearance: Option<Appearance>) {
        let mut set = SET.lock().unwrap();
        if *set == Some(appearance) {
            return;
        }
        *set = Some(appearance);
        // SAFETY: AppKit's shared application and named appearances; `setAppearance:` takes nil
        // for the system's appearance.
        unsafe {
            let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
            let named: *mut Object = match appearance {
                None => std::ptr::null_mut(),
                Some(appearance) => {
                    let name = match appearance {
                        Appearance::Light => "NSAppearanceNameAqua",
                        Appearance::Dark => "NSAppearanceNameDarkAqua",
                    };
                    msg_send![class!(NSAppearance), appearanceNamed: ns_string(name)]
                }
            };
            let _: () = msg_send![app, setAppearance: named];
        }
    }

    /// The accent chosen in System Settings → Appearance, `0xRRGGBB`. On the main thread.
    pub fn accent() -> Option<u32> {
        let byte = |part: f64| (part.clamp(0., 1.) * 255.).round() as u32;
        // SAFETY: class methods of NSColor and NSColorSpace; the results are autoreleased, and a
        // color converted to sRGB has the three components (nil when it can't be converted).
        unsafe {
            let color: *mut Object = msg_send![class!(NSColor), controlAccentColor];
            let space: *mut Object = msg_send![class!(NSColorSpace), sRGBColorSpace];
            let color: *mut Object = msg_send![color, colorUsingColorSpace: space];
            if color.is_null() {
                return None;
            }
            let red: f64 = msg_send![color, redComponent];
            let green: f64 = msg_send![color, greenComponent];
            let blue: f64 = msg_send![color, blueComponent];
            Some((byte(red) << 16) | (byte(green) << 8) | byte(blue))
        }
    }

    /// The system is in dark mode: `AppleInterfaceStyle` is "Dark" (also while it switches by
    /// itself), absent in light mode.
    pub fn system_is_dark() -> bool {
        // SAFETY: NSUserDefaults is thread-safe; `UTF8String` of an NSString lives as long as it.
        unsafe {
            let defaults: *mut Object = msg_send![class!(NSUserDefaults), standardUserDefaults];
            let style: *mut Object =
                msg_send![defaults, stringForKey: ns_string("AppleInterfaceStyle")];
            if style.is_null() {
                return false;
            }
            let utf8: *const c_char = msg_send![style, UTF8String];
            !utf8.is_null() && CStr::from_ptr(utf8).to_bytes() == b"Dark"
        }
    }
}
