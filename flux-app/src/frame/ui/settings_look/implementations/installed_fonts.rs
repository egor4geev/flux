//! The installed fonts: the monospaced ones fit the code, the rest the interface.

use gpui::{App, SharedString, TextSystem, font, px};

/// The installed monospaced families, by name. Asked for when the list opens, not with the page: the
/// fonts that look monospaced are loaded and measured.
pub(in crate::frame::ui::settings_look) fn code_fonts(cx: &App) -> Vec<SharedString> {
    let text = cx.text_system();
    let mut families = candidates(cx);
    families.retain(|family| fits_code(family, text));
    sorted(families).into_iter().map(Into::into).collect()
}

/// The installed proportional families, by name.
pub(in crate::frame::ui::settings_look) fn interface_fonts(cx: &App) -> Vec<SharedString> {
    let monospaced = candidates(cx);
    let mut families = cx.text_system().all_font_names();
    families.retain(|family| !monospaced.contains(family) && !of_signs(family));
    sorted(families).into_iter().map(Into::into).collect()
}

/// Whether a family is named as fonts of pictures are: no text reads in them.
fn of_signs(family: &str) -> bool {
    const MARKS: &[&str] = &[
        "emoji",
        "symbol",
        "dingbats",
        "wingdings",
        "webdings",
        "braille",
        "ornaments",
        "icons",
        "mdl2 assets",
        "lastresort",
    ];
    let family = family.to_lowercase();
    MARKS.iter().any(|mark| family.contains(mark))
}

/// The families the system says are of fixed pitch.
#[cfg(target_os = "macos")]
fn candidates(_: &App) -> Vec<String> {
    fixed_pitch::families()
}

/// The families named as fonts for code are: the rest can't be told apart without loading every
/// font there is.
#[cfg(not(target_os = "macos"))]
fn candidates(cx: &App) -> Vec<String> {
    let mut families = cx.text_system().all_font_names();
    families.retain(|family| named_as_code(family));
    families
}

/// Letters of one width, the narrow and the wide ones: neither a proportional font nor one of signs
/// without letters.
fn fits_code(family: &str, text: &TextSystem) -> bool {
    let id = text.resolve_font(&font(family.to_string()));
    let mut widths = ['i', 'W', 'm', '0', '.']
        .into_iter()
        .map(|letter| text.advance(id, px(100.), letter).map(|size| size.width));
    let Some(Ok(first)) = widths.next() else {
        return false;
    };
    first > px(0.) && widths.all(|width| width.is_ok_and(|width| (width - first).abs() < px(0.5)))
}

/// By name, whatever the case, each once; the system's hidden families (`.SF NS Mono`) go.
fn sorted(mut families: Vec<String>) -> Vec<String> {
    families.retain(|family| !family.is_empty() && !family.starts_with('.'));
    families.sort_by_key(|family| family.to_lowercase());
    families.dedup();
    families
}

/// Whether a family is named as fonts for code are.
#[cfg(any(test, not(target_os = "macos")))]
fn named_as_code(family: &str) -> bool {
    const MARKS: &[&str] = &[
        "mono",
        "code",
        "consol",
        "courier",
        "monaco",
        "menlo",
        "hack",
        "iosevka",
        "terminal",
        "typewriter",
        "fixed",
        "monaspace",
        "hasklig",
        "monoid",
        "pragmata",
        "fantasque",
        "proggy",
        "terminus",
        "input",
        "agave",
        "monofur",
    ];
    let family = family.to_lowercase();
    MARKS.iter().any(|mark| family.contains(mark))
}

#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)] // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature.
mod fixed_pitch {
    use std::ffi::{CStr, c_char};

    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};

    /// `NSFixedPitchFontMask`.
    const FIXED_PITCH: usize = 1 << 10;

    /// The families with a face of fixed pitch, as `NSFontManager` knows them: no font is loaded.
    pub(super) fn families() -> Vec<String> {
        let mut found = Vec::new();
        // SAFETY: AppKit's shared font manager on the main thread; its arrays live until the pool of
        // the event is drained, and the names are copied out of them here.
        unsafe {
            let manager: *mut Object = msg_send![class!(NSFontManager), sharedFontManager];
            let families: *mut Object = msg_send![manager, availableFontFamilies];
            let count: usize = msg_send![families, count];
            for index in 0..count {
                let family: *mut Object = msg_send![families, objectAtIndex: index];
                if has_fixed_face(manager, family) {
                    let name: *const c_char = msg_send![family, UTF8String];
                    if !name.is_null() {
                        found.push(CStr::from_ptr(name).to_string_lossy().into_owned());
                    }
                }
            }
        }
        found
    }

    /// Each face is `[PostScript name, style, weight, traits]`.
    ///
    /// SAFETY: `manager` is the font manager and `family` a name it gave, on the main thread; a nil
    /// array counts none.
    unsafe fn has_fixed_face(manager: *mut Object, family: *mut Object) -> bool {
        unsafe {
            let faces: *mut Object = msg_send![manager, availableMembersOfFontFamily: family];
            let count: usize = msg_send![faces, count];
            (0..count).any(|index| {
                let face: *mut Object = msg_send![faces, objectAtIndex: index];
                let parts: usize = msg_send![face, count];
                if parts < 4 {
                    return false;
                }
                let traits: *mut Object = msg_send![face, objectAtIndex: 3usize];
                let traits: usize = msg_send![traits, unsignedIntegerValue];
                traits & FIXED_PITCH != 0
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_are_listed_by_name_once() {
        let names = ["Menlo", ".SF NS Mono", "hack", "Menlo", "", "Andale Mono"];
        assert_eq!(
            sorted(names.map(str::to_string).to_vec()),
            ["Andale Mono", "hack", "Menlo"]
        );
    }

    #[test]
    fn fonts_for_code_are_told_by_their_names() {
        for family in ["Cascadia Mono", "Consolas", "Fira Code", "Courier New"] {
            assert!(named_as_code(family), "{family}");
        }
        for family in ["Segoe UI", "Arial", "Times New Roman"] {
            assert!(!named_as_code(family), "{family}");
        }
    }

    #[test]
    fn fonts_of_pictures_are_not_for_the_interface() {
        for family in [
            "Apple Color Emoji",
            "Webdings",
            "Segoe MDL2 Assets",
            "Apple Symbols",
        ] {
            assert!(of_signs(family), "{family}");
        }
        for family in ["Helvetica Neue", "Segoe UI", "Georgia"] {
            assert!(!of_signs(family), "{family}");
        }
    }

    /// The system's own answer, on any Mac: Menlo and Courier are there, Helvetica isn't.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_system_knows_its_monospaced_fonts() {
        let families = fixed_pitch::families();
        assert!(families.iter().any(|family| family == "Menlo"));
        assert!(!families.iter().any(|family| family == "Helvetica"));
    }
}
