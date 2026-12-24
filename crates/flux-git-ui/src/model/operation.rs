//! What Flux says about a merge, a rebase, a cherry-pick or a revert in progress, without a window: its name, the step
//! it is at, what is next, and which buttons it has. Drawn by `ui::rows::banner`.

/// The enums, one per file.
mod enums {
    pub(super) mod banner_action;
}
/// The structs, one per file.
mod structs {
    pub(super) mod banner;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod banner;
}

pub(crate) use enums::banner_action::BannerAction;
pub(crate) use structs::banner::Banner;
