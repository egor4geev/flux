//! A plugin's translations: `locales/<language>.toml` in its folder, English text = translation,
//! as Flux's own tables (ADR-018). Flux translates the manifest's strings with them (the palette,
//! the manager, Settings), and the plugin its own through the `i18n` interface.
//!
//! ```toml
//! "Refresh" = "Обновить"
//! "{0} items in {1} files" = "{0} элементов в {1} файлах"
//! ```

/// The structs, one per file.
mod structs {
    pub(super) mod translations;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod translations;
}

pub use structs::translations::Locales;
