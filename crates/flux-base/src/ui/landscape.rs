//! The landscapes of Native (release 0.10.0): a quiet picture of mountains behind the start page and
//! the screens with nothing on them yet. One component draws it for every surface; the scene, the
//! time of day and the motion are the user's (`landscape` in the settings). It never takes the
//! mouse or the focus, and never stands behind code, messages, a terminal or a tree.

/// The enums, one per file.
mod enums {
    pub(super) mod surface;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod drawing;
}

pub use enums::surface::Surface;
pub use implementations::drawing::landscape;
