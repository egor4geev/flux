//! The parameters of Settings → Appearance.

use gpui::{App, SharedString};
use serde_json::Value;

use crate::base::icons::IconName;
use crate::base::params::{Choice, Control, Extra, Param};
use crate::base::settings::{self, Accent};
use crate::base::theme::{self, Appearance, PALETTES, Scheme};
use crate::frame::ui::settings_look::implementations::accent::{
    accent_choices, accent_key, set_accent,
};
use crate::i18n::tr;

/// The heading of the cards with the schemes, and the place links to the scheme lead to.
pub(in crate::frame::ui::settings_look) const SCHEME: &str = "appearance.scheme";

/// The mode, the scheme or two (one for each mode of the system), the accent, the colors of the code.
pub(in crate::frame::ui) fn appearance_params(cx: &App) -> Vec<Param> {
    let mut params = vec![mode(cx)];
    if settings::appearance(cx).sync_with_os {
        params.push(scheme_for(Appearance::Light, cx));
        params.push(scheme_for(Appearance::Dark, cx));
    } else {
        params.push(scheme(cx));
    }
    params.push(accent(cx));
    params.push(syntax(cx));
    params
}

/// While the mode is the system's, the scheme is two parameters, and the cards choose the one in sight:
/// the search still finds them by their name.
pub(in crate::frame::ui) fn appearance_extras(cx: &App) -> Vec<Extra> {
    let cards = Extra::new(SCHEME, tr("Color scheme"))
        .hint(tr("The colors of the window and of the code."))
        .words(tr("theme palette colors"));
    if settings::appearance(cx).sync_with_os {
        vec![cards]
    } else {
        Vec::new()
    }
}

fn mode(cx: &App) -> Param {
    let kept = settings::appearance(cx);
    let now = match (kept.sync_with_os, shown(cx)) {
        (true, _) => "system",
        (false, Appearance::Light) => "light",
        (false, Appearance::Dark) => "dark",
    };
    let with_icon = |value: &str, label, icon| Choice {
        icon: Some(icon),
        ..Choice::new(value, label)
    };
    let choices = vec![
        with_icon("light", tr("Light mode"), IconName::Sun),
        with_icon("dark", tr("Dark mode"), IconName::Moon),
        Choice::new("system", tr("System mode")),
    ];
    Param::new(
        "appearance.mode",
        tr("Mode"),
        Control::Segments(choices),
        now,
        "system",
        |value, _, cx| match value.as_str() {
            Some("light") => theme::fix_appearance(Appearance::Light, cx),
            Some("dark") => theme::fix_appearance(Appearance::Dark, cx),
            _ => theme::set_sync_with_os(true, cx),
        },
    )
    .heading(tr("Mode"))
    .hint(tr("Light, dark, or together with the system."))
    .words(tr("theme night day sync"))
}

/// The appearance of the chosen theme, not of the one tried for a moment.
fn shown(cx: &App) -> Appearance {
    theme::by_name(&theme::chosen(cx), cx).map_or(Appearance::Dark, |theme| theme.appearance)
}

/// The scheme of the theme `name`, or the default one.
pub(in crate::frame::ui::settings_look) fn scheme_of<'a>(
    schemes: &'a [Scheme],
    name: &str,
) -> Option<&'a Scheme> {
    schemes
        .iter()
        .find(|scheme| scheme.has(name))
        .or_else(|| schemes.first())
}

fn scheme_choices(schemes: &[Scheme], appearance: Option<Appearance>) -> Vec<Choice> {
    schemes
        .iter()
        .filter(|scheme| appearance.is_none_or(|appearance| scheme.theme(appearance).is_some()))
        .map(|scheme| Choice::new(scheme.name.to_string(), scheme.name.clone()))
        .collect()
}

fn scheme(cx: &App) -> Param {
    let schemes = theme::schemes(cx);
    let now = scheme_of(&schemes, &theme::chosen(cx)).map(|scheme| scheme.name.to_string());
    Param::new(
        SCHEME,
        tr("Color scheme"),
        Control::Own(scheme_choices(&schemes, None)),
        now,
        PALETTES[0].name,
        |value, _, cx| {
            let schemes = theme::schemes(cx);
            let wanted = schemes
                .iter()
                .find(|scheme| *value == *scheme.name.as_ref());
            if let Some(scheme) = wanted {
                theme::select_scheme(scheme, cx);
            }
        },
    )
    .heading(tr("Color scheme"))
    .hint(tr("The colors of the window and of the code."))
    .words(tr("theme palette colors"))
}

/// The scheme for one of the system's modes.
fn scheme_for(appearance: Appearance, cx: &App) -> Param {
    let schemes = theme::schemes(cx);
    let kept = settings::appearance(cx);
    let (id, label, hint, kept) = match appearance {
        Appearance::Light => (
            "appearance.light_theme",
            tr("Scheme for the light mode"),
            tr("While the system is light."),
            kept.light_theme,
        ),
        Appearance::Dark => (
            "appearance.dark_theme",
            tr("Scheme for the dark mode"),
            tr("While the system is dark."),
            kept.dark_theme,
        ),
    };
    let default: SharedString = PALETTES[0].theme(appearance).into();
    let name = kept.map_or(default, SharedString::from);
    let now = scheme_of(&schemes, &name).map(|scheme| scheme.name.to_string());
    Param::new(
        id,
        label,
        Control::Select(scheme_choices(&schemes, Some(appearance))),
        now,
        PALETTES[0].name,
        move |value, _, cx| {
            let theme = theme::schemes(cx)
                .iter()
                .find(|scheme| *value == *scheme.name.as_ref())
                .and_then(|scheme| scheme.theme(appearance).cloned());
            if let Some(theme) = theme {
                theme::select_for(appearance, &theme, cx);
            }
        },
    )
    .heading(tr("Mode"))
    .hint(hint)
    .words(tr("theme palette colors"))
}

fn accent(cx: &App) -> Param {
    let now = settings::appearance(cx).accent;
    Param::new(
        "appearance.accent",
        tr("Accent"),
        Control::Own(accent_choices(now)),
        accent_key(now),
        accent_key(Accent::default()),
        |value, _, cx| {
            if let Some(accent) = value.as_str().and_then(Accent::from_key) {
                set_accent(accent, cx);
            }
        },
    )
    .heading(tr("Accent and code"))
    .hint(tr("The buttons, the selection and the links."))
    .words(tr("color highlight tint"))
}

fn syntax(cx: &App) -> Param {
    let appearance = shown(cx);
    let own = Choice::new(Value::Null, tr("As in the scheme"));
    let sets = theme::code_color_sets(appearance, cx)
        .into_iter()
        .map(|name| Choice::new(name.to_string(), name));
    Param::new(
        "appearance.syntax",
        tr("Colors of the code"),
        Control::Select(std::iter::once(own).chain(sets).collect()),
        settings::appearance(cx).syntax,
        Value::Null,
        |value, _, cx| {
            let set = value.as_str().map(str::to_string);
            settings::update_appearance(cx, |appearance| appearance.syntax = set);
            theme::apply(cx);
        },
    )
    .heading(tr("Accent and code"))
    .hint(tr("The set of colors for keywords, strings and types."))
    .words(tr("syntax highlighting"))
}
