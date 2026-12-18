//! Icons: monochrome 16×16 SVGs embedded in the binary. gpui draws an SVG as a mask, so the element
//! sets the color (`text_color`) and one file works in any color. A file's icon and its color are
//! chosen by name ([`file_icon`]), a directory's by [`folder_icon`]: from the set of file icons in
//! use (since stage 8.3 they are plugins; Flux's own set is the bundled `flux.icons`), otherwise the
//! plain file and folder icons.
//!
//! Plugins (stage 8) name their icons in views and manifests ([`plugin_icon`]): a built-in icon by
//! its file name, a file type by a file name, or an SVG of their own folder, served by [`Assets`]
//! under `plugins/<id>/…` once the plugin's files are registered ([`register_plugin_files`]).
//!
//! Stage 8.3: a file's icon comes from the chosen set of file icons — a plugin's
//! ([`crate::base::icon_themes`]), then from the language plugin of the file's type; an icon of a plugin
//! is one of its SVGs ([`IconSource::Asset`]), drawn as a mask in the set's color or, for a
//! full-color set, in its own colors ([`FileIcon::multicolor`]).

/// The enums, one per file.
mod enums {
    pub(super) mod icon_source;
    pub(super) mod plugin_icon;
}
/// The structs, one per file.
mod structs {
    pub(super) mod assets;
    pub(super) mod file_icon;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod agent_icons;
    pub(super) mod assets;
    pub(super) mod file_icon;
    pub(super) mod file_icons;
    pub(super) mod icon_drawing;
    pub(super) mod icon_names;
    pub(super) mod icon_source;
    pub(super) mod plugin_assets;
    pub(super) mod plugin_icon;
}

pub use enums::icon_source::IconSource;
pub use enums::plugin_icon::PluginIcon;
pub use implementations::agent_icons::agent_avatar_tile;
pub use implementations::agent_icons::agent_brand_color;
pub use implementations::agent_icons::agent_brand_icon;
pub use implementations::agent_icons::agent_icon;
pub use implementations::agent_icons::agent_icon_name;
pub use implementations::assets::GEMINI_LOGO;
pub use implementations::assets::LOGO;
pub use implementations::file_icons::builtin_file_icon;
pub use implementations::file_icons::builtin_folder_icon;
pub use implementations::file_icons::file_icon;
pub use implementations::file_icons::folder_icon;
pub use implementations::file_icons::source_icon;
pub use implementations::icon_drawing::ICON_SIZE;
pub use implementations::icon_drawing::chevron;
pub use implementations::icon_drawing::glyph;
pub use implementations::icon_drawing::icon;
pub use implementations::icon_drawing::icon_at;
pub use implementations::plugin_assets::plugin_asset;
pub use implementations::plugin_assets::plugin_folder;
pub use implementations::plugin_assets::plugin_icon;
pub use implementations::plugin_assets::register_plugin_files;
pub use implementations::plugin_assets::unregister_plugin_files;
pub use structs::assets::Assets;
pub use structs::file_icon::FileIcon;

use implementations::plugin_assets::{PLUGIN_ASSETS, PLUGIN_FILES};

pub use implementations::icon_names::IconName;
