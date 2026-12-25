use gpui::prelude::*;
use gpui::{Animation, AnimationExt as _, App, IntoElement, Window, canvas, div};

use crate::motion;
use crate::theme::{Theme, UiColors};
use crate::ui::params::implementations::target::{FLASH, reached};
use crate::ui::params::{Place, Target};

/// How strong the flash is, and which part of its time it stays so before it fades.
const STRENGTH: f32 = 0.17;

const STEADY: f32 = 0.55;

impl RenderOnce for Place {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let place = div().absolute().inset_0();
        let Some(target) = Target::at(&self.id, window, cx) else {
            return place;
        };
        let number = target.number;
        if target.reached.is_none() {
            return place.child(
                canvas(
                    move |bounds, window, cx| {
                        window.defer(cx, move |window, cx| reached(number, bounds, window, cx));
                    },
                    |_, _, _, _| {},
                )
                .size_full(),
            );
        }
        let color = Theme::ui(cx).accent;
        let flash = self
            .corners
            .round(div())
            .size_full()
            .bg(UiColors::tint(color, STRENGTH));
        if !motion::enabled() {
            return place.child(flash);
        }
        place.child(flash.with_animation(
            ("params-flash", number),
            Animation::new(FLASH),
            |flash, t| {
                let left = 1. - ((t - STEADY) / (1. - STEADY)).max(0.);
                flash.opacity(left)
            },
        ))
    }
}
