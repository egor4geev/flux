//! Settings → Updates (part 10.8; JetBrains IDEs: Appearance & Behavior → System Settings →
//! Updates): this version and its channel, Check Now with its answer right on the page, whether
//! Flux checks by itself, and the channel — Stable or Beta.

/// The structs, one per file.
mod structs {
    pub(super) mod updates_settings_page;
}
/// The code: the page and its view, the release notes from it, the channel's words, the rows
/// and cards of the settings pages.
mod implementations {
    pub(super) mod page_parts;
    mod updates_settings_page;
}

pub(crate) use implementations::page_parts::card;
pub use implementations::page_parts::channel_color;
pub use implementations::page_parts::channel_label;
use implementations::page_parts::show_notes;
pub(crate) use implementations::page_parts::switch_row;
pub use structs::updates_settings_page::UpdatesSettingsPage;
