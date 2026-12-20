//! Animation curves, timing, interpolation and the motion setting.

/// The enums, one per file.
mod enums {
    pub(super) mod curve;
}
/// The structs, one per file.
mod structs {
    pub(super) mod height_glide;
    pub(super) mod transition_state;
}
/// The traits, one per file.
mod traits {
    pub(super) mod animatable;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod animatable;
    pub(super) mod animation_switch;
    pub(super) mod curve;
    pub(super) mod height_glide;
    pub(super) mod motion_tokens;
    pub(super) mod timing;
    pub(super) mod transition_state;
}

pub use enums::curve::Curve;
pub use implementations::animatable::mix;
pub use implementations::animation_switch::apply;
pub use implementations::animation_switch::enabled;
pub use implementations::animation_switch::reduce_motion;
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
pub(in crate::base) use implementations::motion_tokens::PRESS_SCALE;
pub use implementations::motion_tokens::RELEASE;
pub use implementations::motion_tokens::SCROLL;
pub use implementations::motion_tokens::SLIDE;
pub use implementations::motion_tokens::SMOOTH;
use implementations::timing::ease_out_cubic;
pub use implementations::timing::lerp;
pub use implementations::timing::progress;
pub use implementations::timing::running;
pub use implementations::timing::stagger;
pub(in crate::base) use structs::height_glide::HeightGlide;
pub(in crate::base) use structs::transition_state::TransitionState;
pub use traits::animatable::Animatable;
