//! The accent: the color of the buttons, the selection, the links and the caret. The theme has its
//! own; the user may choose another one for every theme, or the system's (Settings → Appearance).

use gpui::{App, Hsla, Rgba, rgb};

use crate::api::Appearance;
#[cfg(target_os = "macos")]
use crate::model::theme::appkit;
use crate::model::theme::{Theme, UiColors, apply, contrast};
use crate::settings::{self, Accent};

/// How much of a color chosen for light themes is the color itself, the rest being [`INK`]: the
/// colors offered are made for dark themes, and a light one needs a deeper shade.
const LIGHT_SHARE: f32 = 0.68;

const INK: u32 = 0x00102a;

/// The least contrast (WCAG) of a shape on its background, and of a text.
const SHAPE: f32 = 3.;

pub(in crate::model::theme) const TEXT: f32 = 4.5;

/// How far a token's hue may be from the accent's and still be its shade (of a whole turn).
const NEAR_HUE: f32 = 0.07;

/// The accent the system has; `None` — the system has none to tell.
pub fn system_accent() -> Option<Hsla> {
    #[cfg(target_os = "macos")]
    let color = appkit::accent();
    #[cfg(windows)]
    let color = windows_accent();
    #[cfg(not(any(target_os = "macos", windows)))]
    let color: Option<u32> = None;
    color.map(|color| rgb(color).into())
}

/// The user may have come back from the system's settings: a theme with the system's accent takes
/// the new one.
pub fn system_accent_may_have_changed(cx: &mut App) {
    if settings::appearance(cx).accent == Accent::System {
        apply(cx);
    }
}

/// `theme` with the accent the settings choose.
pub(in crate::model::theme) fn with_chosen_accent(theme: Theme, cx: &App) -> Theme {
    match settings::appearance(cx).accent {
        Accent::Theme => theme,
        Accent::System => match system_accent() {
            // The system's shade is made for its light and dark looks both.
            Some(color) => with_accent(theme, color),
            None => theme,
        },
        Accent::Color(color) => {
            let color = match theme.appearance {
                Appearance::Dark => rgb(color).into(),
                Appearance::Light => mix(rgb(color), rgb(INK), LIGHT_SHARE),
            };
            with_accent(theme, color)
        }
    }
}

/// `theme` with `color` for its accent, a little lighter or darker where it wouldn't read. The
/// tokens the theme draws in another color stay: a gray selection, a blue that means something.
fn with_accent(mut theme: Theme, color: Hsla) -> Theme {
    let backgrounds = text_backgrounds(&theme.ui);
    let own = [theme.ui.accent, theme.ui.accent_text];
    let color = readable(Hsla { a: 1., ..color }, &backgrounds, SHAPE);
    let ui = &mut theme.ui;
    ui.accent = color;
    ui.on_accent = ui.accent_label();
    ui.accent_soft = Hsla {
        a: ui.accent_soft.a,
        ..color
    };
    // The text of a selected row lies on the soft accent too.
    let selected = backgrounds.map(|background| background.blend(ui.accent_soft));
    let text = readable(readable(color, &backgrounds, TEXT), &selected, TEXT);
    let ui = &mut theme.ui;
    ui.accent_text = text;
    for token in [
        &mut ui.frame_glow,
        &mut ui.list_selected,
        &mut ui.list_selected_inactive,
        &mut ui.focus_border,
        &mut ui.focus_ring,
        &mut ui.drop_target,
        &mut ui.selection,
        &mut ui.cursor,
        &mut ui.match_text,
        &mut ui.blame_recent,
        &mut theme.terminal.cursor,
    ] {
        *token = replaced(*token, own, [color, text]);
    }
    // A folder is of the accent only in the themes that say so.
    if same_color(ui.folder, own[0]) {
        ui.folder = color;
    }
    theme
}

/// What a text may lie on: an island over the frame (without the desktop behind it), the editor, a
/// popup.
pub(in crate::model::theme) fn text_backgrounds(ui: &UiColors) -> [Hsla; 3] {
    let frame = Hsla { a: 1., ..ui.frame };
    [frame.blend(ui.island), frame.blend(ui.editor), ui.elevated]
}

/// `color`, lighter on dark `backgrounds` and darker on light ones, just enough for the contrast
/// `least` with each of them.
pub(in crate::model::theme) fn readable(mut color: Hsla, backgrounds: &[Hsla], least: f32) -> Hsla {
    const STEP: f32 = 0.01;
    let step = match backgrounds.iter().all(|background| {
        contrast(gpui::white(), *background) >= contrast(gpui::black(), *background)
    }) {
        true => STEP,
        false => -STEP,
    };
    while !backgrounds
        .iter()
        .all(|background| contrast(color, *background) >= least)
    {
        let lightness = color.l + step;
        if !(0. ..=1.).contains(&lightness) {
            break;
        }
        color.l = lightness;
    }
    color
}

/// `token` in the `new` accent (its solid color, its text), if it is a shade of the theme's `own`;
/// the opacity stays.
fn replaced(token: Hsla, own: [Hsla; 2], new: [Hsla; 2]) -> Hsla {
    let color = if same_color(token, own[1]) && !same_color(own[0], own[1]) {
        new[1]
    } else if same_color(token, own[0]) || near(token, own[0]) {
        new[0]
    } else {
        return token;
    };
    Hsla {
        a: token.a,
        ..color
    }
}

/// The same color, whatever the opacity.
fn same_color(one: Hsla, other: Hsla) -> bool {
    let bytes = |color: Hsla| u32::from(Rgba::from(Hsla { a: 1., ..color }));
    bytes(one) == bytes(other)
}

/// Shades of one color: both are colored, and their hues are close.
fn near(one: Hsla, other: Hsla) -> bool {
    const COLORED: f32 = 0.2;
    let apart = (one.h - other.h).abs();
    one.s >= COLORED && other.s >= COLORED && apart.min(1. - apart) <= NEAR_HUE
}

/// `share` of one color, the rest of the other, in sRGB.
pub(in crate::model::theme) fn mix(one: Rgba, other: Rgba, share: f32) -> Hsla {
    let part = |one: f32, other: f32| one * share + other * (1. - share);
    Hsla::from(Rgba {
        r: part(one.r, other.r),
        g: part(one.g, other.g),
        b: part(one.b, other.b),
        a: 1.,
    })
}

/// The accent chosen in Settings → Personalization → Colors, `0xRRGGBB`: Windows keeps it as
/// `0xAABBGGRR`.
#[cfg(windows)]
fn windows_accent() -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};

    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain(Some(0)).collect() };
    let (key, value) = (wide(r"Software\Microsoft\Windows\DWM"), wide("AccentColor"));
    let mut color = 0u32;
    let mut bytes = 4u32;
    // SAFETY: NUL-terminated names; the call writes one DWORD into `color`.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut color).cast(),
            &mut bytes,
        )
    };
    (read == 0).then_some(((color & 0xff) << 16) | (color & 0xff00) | ((color >> 16) & 0xff))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::theme::parse_theme;

    /// The colors Settings offers, those of macOS, and some a user may pick without thinking.
    const COLORS: [u32; 20] = [
        0x86b4e0, 0x78b8b3, 0xe5ac76, 0xb5a2e8, 0xdd8c8a, 0xa7bc7c, 0x569fff, 0x007aff, 0xa550a7,
        0xf74f9e, 0xff5257, 0xf7821b, 0xffc600, 0x62ba46, 0x8c8c8c, 0x000000, 0xffffff, 0xffff00,
        0x0000ff, 0x808080,
    ];

    fn themes() -> [Theme; 4] {
        [
            Theme::native(Appearance::Dark),
            Theme::native(Appearance::Light),
            Theme::flux_night(),
            Theme::flux_day(),
        ]
    }

    #[test]
    fn any_accent_reads_on_any_theme() {
        for theme in themes() {
            for color in COLORS {
                let theme = with_accent(theme.clone(), rgb(color).into());
                let ui = theme.ui;
                for background in text_backgrounds(&ui) {
                    let name = format!("{}: #{color:06x}", theme.name);
                    let shape = contrast(ui.accent, background);
                    assert!(shape >= SHAPE, "{name}: {shape:.2}");
                    for background in [background, background.blend(ui.accent_soft)] {
                        let text = contrast(ui.accent_text, background);
                        assert!(text >= TEXT, "{name}: {text:.2}");
                    }
                }
                assert!(contrast(ui.accent_label(), ui.accent) >= SHAPE);
            }
        }
    }

    #[test]
    fn the_accent_takes_its_shades_along_and_nothing_else() {
        let orange = Hsla::from(rgb(0xe5ac76));
        for native in [
            Theme::native(Appearance::Dark),
            Theme::native(Appearance::Light),
        ] {
            let theme = with_accent(native.clone(), orange);
            let (was, now) = (native.ui, theme.ui);
            for (was, now) in [
                (was.accent_soft, now.accent_soft),
                (was.list_selected, now.list_selected),
                (was.list_selected_inactive, now.list_selected_inactive),
                (was.focus_border, now.focus_border),
                (was.selection, now.selection),
                (was.cursor, now.cursor),
                (was.frame_glow, now.frame_glow),
                (was.blame_recent, now.blame_recent),
                (was.folder, now.folder),
                (native.terminal.cursor, theme.terminal.cursor),
            ] {
                assert!(same_color(now, theme.ui.accent));
                assert_eq!(now.a, was.a);
            }
            assert_eq!(now.match_text, now.accent_text);
            // Shades with a meaning stay, though Native's accent is a blue too.
            assert_eq!((was.blue, was.info), (now.blue, now.info));
            assert_eq!(was.diff_modified, now.diff_modified);
            assert_eq!(was.foreground, now.foreground);
            assert_eq!(theme.syntax, native.syntax);
        }
        // A gray selection isn't of the accent, a caret in its text shade is.
        let gray =
            parse_theme("name = \"X\"\nappearance = \"dark\"\n[ui]\nselection = \"#ffffff33\"\n")
                .unwrap();
        let theme = with_accent(gray.clone(), orange);
        assert_eq!(theme.ui.selection, gray.ui.selection);
        assert_eq!(theme.ui.cursor, theme.ui.accent_text);
        assert_eq!(theme.ui.folder, gray.ui.folder);
    }

    /// The light shades of the colors offered are those the light palettes have.
    #[test]
    fn a_light_theme_gets_a_deeper_shade() {
        for (color, deeper) in [
            (0x86b4e0, 0x5b80a6),
            (0x78b8b3, 0x528287),
            (0xe5ac76, 0x9c7a5e),
        ] {
            let found = Rgba::from(mix(rgb(color), rgb(INK), LIGHT_SHARE));
            let wanted = rgb(deeper);
            for (found, wanted) in [
                (found.r, wanted.r),
                (found.g, wanted.g),
                (found.b, wanted.b),
            ] {
                assert!((found - wanted).abs() < 1.5 / 255., "#{deeper:06x}");
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_tells_its_accent() {
        assert!(system_accent().is_some_and(|color| color.a == 1.));
    }
}
