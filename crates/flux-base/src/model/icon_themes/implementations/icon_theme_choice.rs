//! The sets that may be chosen, the one in use, choosing one.

use std::sync::{Arc, LazyLock, RwLock};

use gpui::{App, SharedString};

use crate::api::IconThemeInfo;
use crate::model::icon_themes::State;
use crate::settings;

/// The name of Flux's own set (the bundled plugin `flux.icons`): the default.
pub const FLUX_ICONS: &str = "Flux Icons";

pub(in crate::model::icon_themes) static STATE: LazyLock<RwLock<State>> =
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
