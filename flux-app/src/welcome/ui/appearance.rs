//! The look (the guide's second slide): the scheme and its mode, the landscape, the look of the
//! panels, the density of the rows, the scale. The cards and the controls are those of Settings →
//! Appearance, Landscape and Interface; everything applies at once, to the guide too.

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};

use super::guide::{WelcomeGuide, heading, part};
use crate::base::params::{Param, ParamControl};
use crate::base::theme::Theme;
use crate::frame::settings_look::{appearance_params, interface_params, small_scene_cards};
use crate::i18n::tr;

/// The picture on a landscape's card.
const SCENE: f32 = 42.;

/// The parameters of the interface chosen here, in their order.
const LOOK: [&str; 3] = [
    "appearance.ui_style",
    "appearance.density",
    "appearance.ui_scale",
];

pub fn render(guide: &mut WelcomeGuide, cx: &mut Context<WelcomeGuide>) -> AnyElement {
    let ui = Theme::ui(cx);
    let mode = find(appearance_params(cx), "appearance.mode")
        .map(|param| ParamControl::new(param).into_any_element());
    let scenes = small_scene_cards(&guide.landscapes, SCENE, cx);
    let mut interface = interface_params(cx);
    let look = LOOK.into_iter().filter_map(|id| {
        let at = interface.iter().position(|param| param.id == id)?;
        let param = interface.swap_remove(at);
        Some(part(
            param.label.clone(),
            None,
            ParamControl::new(param),
            ui,
        ))
    });
    div()
        .flex()
        .flex_col()
        .child(heading(
            tr("How Flux Will Look"),
            tr("Everything changes at once. Later it is in Settings, in Appearance and Interface."),
            ui,
        ))
        .child(part(tr("Color scheme"), mode, guide.schemes.clone(), ui))
        .children(scenes.map(|scenes| part(tr("Landscape"), None, scenes, ui).mt(px(12.))))
        .child(
            div()
                .mt(px(12.))
                .flex()
                .flex_wrap()
                .gap_x(px(30.))
                .gap_y(px(12.))
                .children(look),
        )
        .into_any_element()
}

fn find(params: Vec<Param>, id: &str) -> Option<Param> {
    params.into_iter().find(|param| param.id == id)
}
