//! Motion (2026-10-28): how Flux moves. The author chose a lively character, as Liquid Glass:
//! springs with a light overshoot, popovers growing out of the place they came from, buttons that
//! spring back when let go, cards sliding in, switches gliding. The rules (wiki: Design Tokens →
//! Движение):
//!
//! - **Nothing waits for an animation.** An element is interactive and focused from its first
//!   frame; one that has closed takes no input while it fades out ([`inert`]).
//! - **Nothing animates on the path of input**: typing, the caret, scrolling by hand, a selection
//!   moved with the keyboard. Jumps (go to definition, the next match) do glide.
//! - **Nothing animates while idle.** Every animation ends; the repeating pulses tick at 30 fps
//!   (the gpui patch), so a still window draws no frames.
//! - **Off is off**: Settings → Appearance → Interface → Animations, or macOS's "Reduce motion" —
//!   things simply appear, as before.
//!
//! The pieces:
//! - curves ([`Curve`]) and the tokens of the design system ([`POP`], [`BOUNCE`], [`SMOOTH`]…);
//! - [`Appear`] — an element coming into view (popover, card, row), keyed by an id;
//! - [`TransitionExt::with_transition`] — a value gliding to its new target whenever it changes (a
//!   switch's knob, a tab's highlight, a panel's width), as SwiftUI's implicit animations;
//! - [`progress`] / [`Leaving`] — animations driven by a model's own timestamps: what appears
//!   in a list that recycles its rows, what has left and fades out;
//! - the gpui patch — `transform_scale` / `transform_origin` / `transform_translate` on any
//!   element (paint only: layout and the mouse keep the real bounds), hover and press styles that
//!   fade ([`apply`]), `Window::with_inert`.

/// The enums, one per file.
mod enums {
    pub(super) mod curve;
    pub(super) mod look;
}
/// The structs, one per file.
mod structs {
    pub(super) mod appear;
    pub(super) mod disclosure;
    pub(super) mod from_point;
    pub(super) mod glide_height;
    pub(super) mod height_glide;
    pub(super) mod inert;
    pub(super) mod leaving;
    pub(super) mod transition;
    pub(super) mod transition_state;
    pub(super) mod turn;
    pub(super) mod unfold;
}
/// The traits, one per file.
mod traits {
    pub(super) mod animatable;
    pub(super) mod transition_ext;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod animatable;
    pub(super) mod animation_switch;
    pub(super) mod appear;
    pub(super) mod curve;
    pub(super) mod disclosure;
    pub(super) mod from_point;
    pub(super) mod glide_height;
    pub(super) mod height_glide;
    pub(super) mod inert;
    pub(super) mod leaving;
    pub(super) mod leaving_styles;
    pub(super) mod motion_tokens;
    pub(super) mod timing;
    pub(super) mod transition;
    pub(super) mod transition_ext;
    pub(super) mod transition_state;
}

pub use enums::curve::Curve;
pub use implementations::animatable::mix;
pub use implementations::animation_switch::apply;
pub use implementations::animation_switch::enabled;
pub use implementations::animation_switch::reduce_motion;
pub use implementations::disclosure::UNFOLD_DROP;
pub use implementations::disclosure::unfold_style;
pub use implementations::glide_height::glide_height;
pub use implementations::inert::inert;
pub use implementations::leaving_styles::leaving_from;
pub use implementations::leaving_styles::leaving_style;
pub use implementations::motion_tokens::BOUNCE;
pub use implementations::motion_tokens::DIALOG_SCALE;
pub use implementations::motion_tokens::EXIT;
pub use implementations::motion_tokens::EXIT_SCALE;
pub use implementations::motion_tokens::FADE;
pub use implementations::motion_tokens::HOVER_IN;
pub use implementations::motion_tokens::HOVER_OUT;
pub use implementations::motion_tokens::POP;
pub use implementations::motion_tokens::POP_SCALE;
pub use implementations::motion_tokens::PRESS_IN;
pub use implementations::motion_tokens::RELEASE;
pub use implementations::motion_tokens::SCROLL;
pub use implementations::motion_tokens::SLIDE;
pub use implementations::motion_tokens::SMOOTH;
pub use implementations::motion_tokens::press;
pub use implementations::timing::animate;
pub use implementations::timing::lerp;
pub use implementations::timing::progress;
pub use implementations::timing::running;
pub use implementations::timing::stagger;
pub use structs::appear::Appear;
pub use structs::disclosure::Disclosure;
pub use structs::from_point::FromPoint;
pub use structs::glide_height::GlideHeight;
pub use structs::inert::Inert;
pub use structs::leaving::Leaving;
pub use structs::transition::Transition;
pub use traits::animatable::Animatable;
pub use traits::transition_ext::TransitionExt;

use enums::look::Look;
use implementations::animation_switch::slow_motion;
use implementations::timing::ease_out_cubic;
use structs::height_glide::HeightGlide;
use structs::transition_state::TransitionState;
use structs::turn::Turn;
use structs::unfold::Unfold;

pub(crate) use crate::base::api::Easing;
