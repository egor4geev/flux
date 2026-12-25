//! The accents offered, as swatches, and a color of one's own.

use gpui::prelude::*;
use gpui::{App, Div, Hsla, SharedString, Stateful, div, px, rgb};
use serde_json::Value;

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::{Choice, Control, Param, by_keys};
use crate::base::settings::{self, Accent};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;

/// The colors offered besides the system's and the scheme's own.
const COLORS: [u32; 7] = [
    0x86_b4_e0, 0x78_b8_b3, 0xe5_ac_76, 0xb5_a2_e8, 0xdd_8c_8a, 0xa7_bc_7c, 0x56_9f_ff,
];

fn color_name(color: u32) -> &'static str {
    match color {
        0x86_b4_e0 => tr("Sky blue"),
        0x78_b8_b3 => tr("Teal"),
        0xe5_ac_76 => tr("Sand"),
        0xb5_a2_e8 => tr("Lavender"),
        0xdd_8c_8a => tr("Coral"),
        0xa7_bc_7c => tr("Olive"),
        _ => tr("Bright blue"),
    }
}

/// The accents there are to choose from; the user's own color among them while it is in use.
fn accents(now: Accent) -> Vec<Accent> {
    let mut accents: Vec<Accent> = Vec::new();
    if theme::system_accent().is_some() || now == Accent::System {
        accents.push(Accent::System);
    }
    accents.push(Accent::Theme);
    accents.extend(COLORS.map(Accent::Color));
    if !accents.contains(&now) {
        accents.push(now);
    }
    accents
}

fn accent_name(accent: Accent) -> SharedString {
    match accent {
        Accent::Theme => tr("As in the scheme").into(),
        Accent::System => tr("The system’s").into(),
        Accent::Color(color) if COLORS.contains(&color) => color_name(color).into(),
        Accent::Color(_) => accent.key().into(),
    }
}

pub(in crate::frame::ui::settings_look) fn accent_choices(now: Accent) -> Vec<Choice> {
    accents(now)
        .into_iter()
        .map(|accent| Choice::new(accent_key(accent), accent_name(accent)))
        .collect()
}

/// The value of the parameter: as the settings file has it.
pub(in crate::frame::ui::settings_look) fn accent_key(accent: Accent) -> Value {
    accent.key().into()
}

pub(in crate::frame::ui::settings_look) fn set_accent(accent: Accent, cx: &mut App) {
    settings::update_appearance(cx, |appearance| appearance.accent = accent);
    theme::apply(cx);
}

/// The color as the user typed it: six hexadecimal digits, with "#" or without.
pub(in crate::frame::ui::settings_look) fn typed_color(text: &str) -> Option<Accent> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    Accent::from_key(&format!("#{digits}"))
}

/// The color of the swatch.
fn swatch_color(accent: Accent, cx: &App) -> Hsla {
    let own = || {
        let shown = &Theme::get(cx).name;
        theme::by_name(shown, cx).map_or(Theme::ui(cx).accent, |theme| theme.ui.accent)
    };
    match accent {
        Accent::Theme => own(),
        Accent::System => theme::system_accent().unwrap_or_else(own),
        Accent::Color(color) => rgb(color).into(),
    }
}

/// A round sample of a color.
pub(in crate::frame::ui::settings_look) fn sample(color: Hsla, size: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded(px(size / 2.))
        .bg(color)
}

/// The accents as swatches, the chosen one in a ring.
pub(in crate::frame::ui::settings_look) fn swatches(param: &Param, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let now = settings::appearance(cx).accent;
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(5.))
        .children(
            accents(now)
                .into_iter()
                .enumerate()
                .map(|(index, accent)| swatch(index, accent, accent == now, param.clone(), ui, cx)),
        )
}

fn swatch(
    index: usize,
    accent: Accent,
    chosen: bool,
    param: Param,
    ui: UiColors,
    cx: &App,
) -> Stateful<Div> {
    let color = swatch_color(accent, cx);
    let sign = match accent {
        Accent::System if cfg!(target_os = "macos") => Some(IconName::Command),
        Accent::System => Some(IconName::Gauge),
        Accent::Theme => Some(IconName::Palette),
        Accent::Color(_) => None,
    };
    let on_color = UiColors {
        accent: color,
        ..ui
    }
    .accent_label();
    div()
        .id(("accent", index))
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(12.))
        .border_2()
        .border_color(if chosen {
            ui.foreground
        } else {
            gpui::transparent_black()
        })
        .cursor_pointer()
        .when(!chosen, |swatch| {
            swatch.hover(move |swatch| swatch.border_color(ui.input_border))
        })
        .focusable()
        .tab_index(0)
        .when(by_keys(), |swatch| {
            swatch.focus(move |swatch| swatch.border_color(ui.focus_border).bg(ui.accent_soft))
        })
        .child(
            sample(color, 16.)
                .flex()
                .items_center()
                .justify_center()
                .children(sign.map(|name| icon(name, on_color).size(px(10.)))),
        )
        .tooltip(ui::tooltip(accent_name(accent), None))
        .on_click(move |_, window, cx| param.set(&accent_key(accent), window, cx))
}

/// The id of the field for a color of one's own.
pub(in crate::frame::ui) const OWN_COLOR: &str = "appearance.accent.own";

/// The field for a color of one's own, under the swatches. It isn't a parameter of the page: it writes
/// the same one the swatches do.
pub(in crate::frame::ui::settings_look) fn own_color(cx: &App) -> Param {
    let now = match settings::appearance(cx).accent {
        Accent::Color(color) => Accent::Color(color).key(),
        Accent::System | Accent::Theme => String::new(),
    };
    let control = Control::Text {
        placeholder: "#569fff".into(),
        code: true,
    };
    let mut param = Param::new(
        OWN_COLOR,
        tr("Color of your own"),
        control,
        now,
        "",
        |value, _, cx| {
            if let Some(accent) = value.as_str().and_then(typed_color) {
                set_accent(accent, cx);
            }
        },
    )
    .hint(tr(
        "Six digits, as in #569fff. Where the color wouldn’t read, Flux takes a shade of it.",
    ))
    .check(|value| wrong_color(value.as_str().unwrap_or_default()).map(Into::into));
    param.default = None;
    param
}

fn wrong_color(text: &str) -> Option<&'static str> {
    let fine = text.trim().is_empty() || typed_color(text).is_some();
    (!fine).then(|| tr("Six digits from 0 to f are needed: #569fff"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_color_is_six_digits_with_or_without_the_sign() {
        let color = Some(Accent::Color(0x56_9f_ff));
        for text in ["#569fff", "569FFF", "  #569FfF "] {
            assert_eq!(typed_color(text), color, "{text}");
            assert_eq!(wrong_color(text), None);
        }
        for text in [
            "#fff", "569ff", "##569fff", "56 9fff", "blue", "#569ffя", "theme",
        ] {
            assert_eq!(typed_color(text), None, "{text}");
            assert!(wrong_color(text).is_some());
        }
        // Nothing typed yet is no mistake, and changes nothing.
        assert_eq!((typed_color(""), wrong_color("")), (None, None));
    }

    #[test]
    fn a_color_of_ones_own_is_offered_while_it_is_in_use() {
        let own = Accent::Color(0x12_34_56);
        assert!(accents(own).contains(&own));
        assert!(!accents(Accent::Theme).contains(&own));
        for color in COLORS {
            let found = accents(Accent::Color(color))
                .into_iter()
                .filter(|accent| *accent == Accent::Color(color));
            assert_eq!(found.count(), 1);
        }
    }
}
