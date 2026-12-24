//! What the look of Flux is chosen with outside of its pages in Settings
//! ([`settings_look`](crate::frame::ui::settings_look)): the small windows drawn in a theme or in a
//! look, the samples of a set of icons, the names of the looks, the interface language. Quick Switch, the
//! welcome and Settings share them.

/// The enums, one per file.
mod enums {
    pub(super) mod page;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod interface;
    pub(super) mod language;
    mod page;
    pub(super) mod previews;
}

pub(crate) use enums::page::Page;
pub(crate) use implementations::interface::{STYLES, style_name};
pub(crate) use implementations::language::{apply_language, set_language};
pub(crate) use implementations::previews::{
    code_pieces, sample_icons, style_preview, theme_preview,
};
