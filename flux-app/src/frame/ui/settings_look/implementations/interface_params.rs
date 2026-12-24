//! The parameters of Settings → Interface.

use gpui::App;
use serde_json::{Value, json};

use crate::base::components as ui;
use crate::base::icon_themes::{self, FLUX_ICONS};
use crate::base::params::{Choice, Control, Param};
use crate::base::settings::{self, AppearanceSettings, Density, UiStyle};
use crate::base::{motion, theme, ui_scale};
use crate::frame::appearance_settings::{STYLES, style_name};
use crate::frame::ui::settings_look::FontKind;
use crate::i18n::{tr, trf};

pub(in crate::frame::ui::settings_look) const ICONS: &str = "appearance.icon_theme";

const ICON_SIZES: [f32; 6] = [12., 14., 16., 18., 20., 22.];

const CODE_SIZES: [f32; 8] = [11., 12., 13., 14., 15., 16., 17., 18.];

/// The sizes, the fonts, the look of the panels, the icons of files.
pub(in crate::frame::ui) fn interface_params(cx: &App) -> Vec<Param> {
    let kept = settings::appearance(cx);
    vec![
        scale(&kept, cx),
        icon_size(&kept),
        density(&kept),
        font(FontKind::Interface, tr("Interface font"), cx),
        font(FontKind::Code, tr("Code font"), cx),
        code_size(&kept),
        style(&kept),
        animations(&kept),
        file_icons(),
    ]
}

/// A size without the dust a number of the settings file gathers on its way through `f32`.
fn number(size: f32) -> Value {
    json!((f64::from(size) * 1000.).round() / 1000.)
}

/// The `steps`, and among them the size in use when the file holds another.
fn sizes(steps: &[f32], now: Option<f32>, name: impl Fn(f32) -> String) -> Vec<Choice> {
    let mut sizes = steps.to_vec();
    if let Some(now) = now
        && !sizes.iter().any(|size| (size - now).abs() < 0.001)
    {
        let place = sizes.partition_point(|size| *size < now);
        sizes.insert(place, now);
    }
    sizes
        .into_iter()
        .map(|size| Choice::new(number(size), name(size)))
        .collect()
}

fn pixels(size: f32) -> String {
    trf("{0} px", &[&size])
}

fn change(cx: &mut App, change: impl FnOnce(&mut AppearanceSettings)) {
    settings::update_appearance(cx, change);
    theme::apply_fonts(cx);
    cx.refresh_windows();
}

fn scale(kept: &AppearanceSettings, cx: &App) -> Param {
    let keys = [
        ui::shortcut_for(&ui_scale::ZoomIn, cx),
        ui::shortcut_for(&ui_scale::ZoomOut, cx),
        ui::shortcut_for(&ui_scale::ResetZoom, cx),
    ];
    let hint = match &keys {
        [Some(more), Some(less), Some(reset)] => trf(
            "Everything in the window — the panels, the icons, the code — larger or smaller. {0} enlarges, {1} reduces, {2} brings 100% back.",
            &[more, less, reset],
        ),
        _ => tr("Everything in the window — the panels, the icons, the code — larger or smaller.")
            .to_string(),
    };
    Param::new(
        "appearance.ui_scale",
        tr("Scale"),
        Control::Stepper(sizes(ui_scale::STEPS, Some(kept.ui_scale), ui_scale::label)),
        number(kept.ui_scale),
        number(1.),
        |value, _, cx| {
            if let Some(scale) = value.as_f64() {
                ui_scale::set(scale as f32, cx);
            }
        },
    )
    .heading(tr("Size"))
    .hint(hint)
    .words(tr("zoom size larger smaller"))
}

fn icon_size(kept: &AppearanceSettings) -> Param {
    Param::new(
        "appearance.icon_size",
        tr("Icon size"),
        Control::Stepper(sizes(&ICON_SIZES, Some(kept.icon_size), pixels)),
        number(kept.icon_size),
        number(settings::ICON_SIZE),
        |value, _, cx| {
            if let Some(size) = value.as_f64() {
                change(cx, |appearance| appearance.icon_size = size as f32);
            }
        },
    )
    .heading(tr("Size"))
    .hint(tr(
        "The icons on the strips. The buttons around them stay easy to hit.",
    ))
}

fn density(kept: &AppearanceSettings) -> Param {
    Param::new(
        "appearance.density",
        tr("Row density"),
        Control::Segments(vec![
            Choice::new(Density::Spacious.key(), tr("Spacious")),
            Choice::new(Density::Compact.key(), tr("Compact")),
        ]),
        kept.density.key(),
        Density::default().key(),
        |value, _, cx| {
            if let Some(density) = value.as_str().and_then(Density::from_key) {
                change(cx, |appearance| appearance.density = density);
            }
        },
    )
    .heading(tr("Size"))
    .hint(tr("How tall the rows are: lists, the tree, the code."))
}

/// A font by its name; by default, by what the font Flux takes by itself is called.
fn font(kind: FontKind, label: &'static str, cx: &App) -> Param {
    let chosen = kind.chosen(cx);
    // Only a font that is installed is ever in use.
    let gone = chosen.as_ref().filter(|family| *family != kind.used());
    let hint = match (gone, kind) {
        (Some(gone), _) => trf("{0} isn’t installed: Flux takes its own choice.", &[gone]),
        (None, FontKind::Interface) => {
            tr("The panels, the menus, the messages of agents.").to_string()
        }
        (None, FontKind::Code) => tr("The editor, the diffs and the terminal.").to_string(),
    };
    Param::new(
        kind.id(),
        label,
        Control::Own(Vec::new()),
        chosen.unwrap_or_else(|| kind.own_name().to_string()),
        kind.own_name(),
        move |value, _, cx| {
            let family = value.as_str().filter(|family| *family != kind.own_name());
            kind.choose(family.map(|family| family.to_string().into()), cx);
        },
    )
    .heading(tr("Fonts"))
    .hint(hint)
    .words(tr("typeface family"))
}

fn code_size(kept: &AppearanceSettings) -> Param {
    let auto = Choice::new(Value::Null, tr("Auto"));
    let sizes = sizes(&CODE_SIZES, kept.code_size, pixels);
    Param::new(
        "appearance.code_size",
        tr("Code size"),
        Control::Select(std::iter::once(auto).chain(sizes).collect()),
        kept.code_size.map_or(Value::Null, number),
        Value::Null,
        |value, _, cx| {
            let size = value.as_f64().map(|size| size as f32);
            change(cx, |appearance| appearance.code_size = size);
        },
    )
    .heading(tr("Fonts"))
    .hint(tr("“Auto” goes by the row density."))
    .words(tr("font size text"))
}

fn style(kept: &AppearanceSettings) -> Param {
    let choices = STYLES
        .into_iter()
        .map(|style| Choice::new(style.key(), style_name(style)))
        .collect();
    let hint = match kept.ui_style {
        UiStyle::Islands => tr("Rounded panels with air between them."),
        UiStyle::Flat => tr("Panels edge to edge, divided by lines"),
    };
    Param::new(
        "appearance.ui_style",
        tr("Style of the panels"),
        Control::Segments(choices),
        kept.ui_style.key(),
        UiStyle::default().key(),
        |value, _, cx| {
            if let Some(style) = value.as_str().and_then(UiStyle::from_key) {
                ui::set_style(style, cx);
            }
        },
    )
    .heading(tr("Look"))
    .hint(hint)
}

fn animations(kept: &AppearanceSettings) -> Param {
    let reduced = motion::reduce_motion();
    let hint = match reduced {
        true => tr(
            "Reduce motion is on in the system’s settings: everything simply appears, whatever is chosen here.",
        ),
        false => tr(
            "Menus grow out of where they were called, panels glide. Off — everything simply appears. So it does with Reduce motion in the system’s settings.",
        ),
    };
    Param::switch(
        "appearance.animations",
        tr("Animations"),
        kept.animations,
        true,
        |on, _, cx| {
            settings::update_appearance(cx, |appearance| appearance.animations = on);
            motion::apply(cx);
            cx.refresh_windows();
        },
    )
    .heading(tr("Look"))
    .hint(hint)
    .words(tr("motion transitions effects"))
    .enabled(!reduced)
}

fn file_icons() -> Param {
    let sets = icon_themes::available()
        .into_iter()
        .map(|set| Choice::new(set.name.to_string(), set.name))
        .collect();
    let active = icon_themes::active().unwrap_or(FLUX_ICONS.into());
    Param::new(
        ICONS,
        tr("Set of file icons"),
        Control::Own(sets),
        active.to_string(),
        FLUX_ICONS,
        |value, _, cx| {
            if let Some(name) = value.as_str() {
                icon_themes::select(name, cx);
                cx.refresh_windows();
            }
        },
    )
    .heading(tr("File Icons"))
    .hint(tr(
        "The icons of files and folders in the tree, the tabs and the lists.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_of_the_file_stands_among_the_steps() {
        let told = |now| -> Vec<Value> {
            sizes(&[12., 14.], now, pixels)
                .into_iter()
                .map(|choice| choice.value)
                .collect()
        };
        assert_eq!(told(None), [json!(12.), json!(14.)]);
        assert_eq!(told(Some(14.)), [json!(12.), json!(14.)]);
        assert_eq!(told(Some(12.5)), [json!(12.), json!(12.5), json!(14.)]);
        assert_eq!(told(Some(30.)).last(), Some(&json!(30.)));
        // 1.1 of the settings is 1.10000002 as a double.
        assert_eq!(number(1.1), json!(1.1));
        assert_eq!(number(1.75), json!(1.75));
    }
}
