//! The sets that may be chosen, the one in use, choosing one.

use std::sync::{Arc, LazyLock, RwLock};

use gpui::{App, SharedString};

use crate::base::api::IconThemeInfo;
use crate::base::model::icon_themes::State;
use crate::base::settings;

/// The name of Flux's own set (the bundled plugin `flux.icons`): the default.
pub const FLUX_ICONS: &str = "Flux Icons";

pub(in crate::base::model::icon_themes) static STATE: LazyLock<RwLock<State>> =
    LazyLock::new(RwLock::default);

/// The sets that may be chosen.
pub fn available() -> Vec<IconThemeInfo> {
    let state = STATE.read().unwrap();
    let mut list: Vec<IconThemeInfo> = Vec::new();
    for theme in &state.themes {
        // A later plugin's set with the same name takes its place (a plugin under development).
        list.retain(|known| known.name != theme.name);
        list.push(IconThemeInfo {
            name: theme.name.clone(),
            plugin: theme.plugin.clone(),
        });
    }
    list
}

/// The set in use; none — Flux's own icons.
pub fn active() -> Option<SharedString> {
    STATE
        .read()
        .unwrap()
        .active
        .as_ref()
        .map(|theme| theme.name.clone())
}

/// Puts the chosen set (Settings → Appearance → File Icons) in use: the one the settings name,
/// Flux Icons when that one is gone; windows redraw.
pub fn apply(cx: &mut App) {
    let chosen = settings::appearance(cx)
        .icon_theme
        .unwrap_or_else(|| FLUX_ICONS.to_string());
    let changed = {
        let mut state = STATE.write().unwrap();
        let find = |name: &str| {
            state
                .themes
                .iter()
                .rev()
                .find(|theme| theme.name.as_ref() == name)
                .cloned()
        };
        let active = find(&chosen).or_else(|| find(FLUX_ICONS));
        let changed = match (&state.active, &active) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            (None, None) => false,
            _ => true,
        };
        state.active = active;
        changed
    };
    if changed {
        cx.refresh_windows();
    }
}

/// Chooses a set (Settings, Quick Switch): saved in the settings and put in use.
pub fn select(name: &str, cx: &mut App) {
    settings::update_appearance(cx, |appearance| {
        appearance.icon_theme = Some(name.to_string())
    });
    apply(cx);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::base::model::icon_themes::parse_icon_theme;
    use flux_plugin::registry::load_bundled;

    #[test]
    fn the_bundled_set_has_every_icon_it_names() {
        let bundled = crate::plugins::bundled::plugins()
            .iter()
            .map(|plugin| load_bundled(plugin).unwrap())
            .find(|entry| entry.id() == "flux.icons")
            .expect("Flux Icons is bundled");
        let file = &bundled.manifest.icon_themes[0].file;
        let text = bundled.files.read(file).unwrap();
        let mut set = parse_icon_theme("flux.icons", std::str::from_utf8(&text).unwrap()).unwrap();
        assert_eq!(set.name.as_ref(), FLUX_ICONS);
        let missing = set.drop_missing(|path| bundled.files.read(path).is_some());
        assert!(missing.is_empty(), "{missing:?}");
        for (path, svg) in bundled.files.list("icons/").into_iter().map(|path| {
            let svg = bundled.files.read(&path).unwrap();
            (path, String::from_utf8(svg.into_owned()).unwrap())
        }) {
            assert!(svg.contains("viewBox=\"0 0 16 16\""), "{path}");
        }
    }
}
