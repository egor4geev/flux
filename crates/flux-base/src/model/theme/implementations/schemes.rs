//! The color schemes: the themes there are, by pairs. Choosing one keeps the mode — light, dark, or
//! as the system.

use gpui::{App, SharedString};

use crate::api::{Appearance, ThemeInfo};
use crate::model::theme::{
    FLUX_DAY, FLUX_NIGHT, Scheme, Theme, Themes, apply, available, palette_of, same_theme, select,
    select_for, system_appearance,
};
use crate::settings;

/// The scheme of Flux Night and Flux Day.
const DAY_AND_NIGHT: &str = "Day & Night";

impl Scheme {
    /// Its theme of this appearance.
    pub fn theme(&self, appearance: Appearance) -> Option<&SharedString> {
        match appearance {
            Appearance::Light => self.light.as_ref(),
            Appearance::Dark => self.dark.as_ref(),
        }
    }

    /// The theme named `name` is one of the two.
    pub fn has(&self, name: &str) -> bool {
        [&self.light, &self.dark]
            .into_iter()
            .flatten()
            .any(|theme| same_theme(theme, name))
    }
}

/// The schemes that may be chosen, in the themes' order: the palettes of Flux first.
pub fn schemes(cx: &App) -> Vec<Scheme> {
    paired(&available(cx))
}

/// Chooses a scheme. Following the system, it is the scheme of the system's appearance now — the
/// other one keeps its own. A scheme without a theme for the mode shown brings its only one, with
/// its mode; following the system, it changes nothing.
pub fn select_scheme(scheme: &Scheme, cx: &mut App) {
    if settings::appearance(cx).sync_with_os {
        let appearance = system_appearance(cx);
        if let Some(theme) = scheme.theme(appearance) {
            select_for(appearance, theme, cx);
        }
        return;
    }
    // What is chosen, not what a preview shows for a moment.
    cx.default_global::<Themes>().preview = None;
    apply(cx);
    let shown = Theme::get(cx).appearance;
    let theme = scheme
        .theme(shown)
        .or(scheme.light.as_ref())
        .or(scheme.dark.as_ref());
    if let Some(theme) = theme {
        select(theme, cx);
    }
}

/// The name of the scheme of a theme.
fn scheme_name(theme: &str) -> &str {
    if let Some(palette) = palette_of(theme) {
        return palette.name;
    }
    if [FLUX_NIGHT, FLUX_DAY].contains(&theme) {
        return DAY_AND_NIGHT;
    }
    [" Dark", " Light"]
        .into_iter()
        .find_map(|ending| theme.strip_suffix(ending))
        .filter(|name| !name.is_empty())
        .unwrap_or(theme)
}

fn paired(themes: &[ThemeInfo]) -> Vec<Scheme> {
    let mut schemes: Vec<Scheme> = Vec::new();
    for theme in themes {
        let name = scheme_name(&theme.name);
        let known = schemes.iter().position(|scheme| scheme.name == name);
        let index = known.unwrap_or_else(|| {
            schemes.push(Scheme {
                name: name.to_string().into(),
                light: None,
                dark: None,
                plugin: theme.plugin.clone(),
            });
            schemes.len() - 1
        });
        let slot = match theme.appearance {
            Appearance::Light => &mut schemes[index].light,
            Appearance::Dark => &mut schemes[index].dark,
        };
        slot.get_or_insert_with(|| theme.name.clone());
    }
    schemes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_that_go_together_are_one_scheme() {
        let theme = |name: &'static str, appearance, plugin: Option<&'static str>| ThemeInfo {
            name: name.into(),
            appearance,
            plugin: plugin.map(SharedString::from),
        };
        let found = paired(&[
            theme("Native Light", Appearance::Light, Some("flux.themes")),
            theme("Native Dark", Appearance::Dark, Some("flux.themes")),
            theme("Warm Gray Dark", Appearance::Dark, Some("flux.warm-gray")),
            theme("Flux Night", Appearance::Dark, None),
            theme("Flux Day", Appearance::Light, None),
            theme("Monokai", Appearance::Dark, Some("ann.monokai")),
            theme("Solarized Dark", Appearance::Dark, Some("flux.solarized")),
            theme("Solarized Light", Appearance::Light, Some("flux.solarized")),
        ]);
        let said: Vec<_> = found
            .iter()
            .map(|scheme| {
                let theme = |theme: &Option<SharedString>| theme.clone().unwrap_or("—".into());
                format!(
                    "{}: {} + {}",
                    scheme.name,
                    theme(&scheme.light),
                    theme(&scheme.dark)
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                "Native: Native Light + Native Dark",
                "Warm Gray: — + Warm Gray Dark",
                "Day & Night: Flux Day + Flux Night",
                "Monokai: — + Monokai",
                "Solarized: Solarized Light + Solarized Dark",
            ]
        );
        assert_eq!(found[4].plugin, Some("flux.solarized".into()));
        assert!(found[0].has("Native Dark") && !found[0].has("Flux Night"));
        assert_eq!(found[3].theme(Appearance::Light), None);
    }

    #[test]
    fn a_theme_named_by_its_mode_alone_keeps_its_name() {
        assert_eq!(scheme_name(" Dark"), " Dark");
        assert_eq!(scheme_name("Dark"), "Dark");
        assert_eq!(scheme_name("Classic Light"), "Classic");
    }
}
