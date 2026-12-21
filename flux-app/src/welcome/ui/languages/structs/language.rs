use std::sync::Arc;

use flux_plugin::catalog::IndexEntry;
use gpui::SharedString;

/// A language plugin of the catalog, as its tile needs it.
pub(in crate::welcome::ui::languages) struct Language {
    pub(in crate::welcome::ui::languages) entry: Arc<IndexEntry>,
    /// The name in the interface language.
    pub(in crate::welcome::ui::languages) name: SharedString,
    /// It brings a language server (errors, completion), not only highlighting.
    pub(in crate::welcome::ui::languages) server: bool,
    /// The shade of its icon (`icon-color` of its first language).
    pub(in crate::welcome::ui::languages) color: Option<String>,
}
