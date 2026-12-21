use gpui::Hsla;

use crate::view::catalog::CatalogItem;

/// Cached grouped block catalog avoiding per-render disk reads of plugin tool schemas.
pub(in crate::ui::editor) struct CatalogCacheEntry {
    pub(in crate::ui::editor) plugin_gen: u64,
    pub(in crate::ui::editor) lang: &'static str,
    pub(in crate::ui::editor) accent: Hsla,
    pub(in crate::ui::editor) island: Hsla,
    pub(in crate::ui::editor) groups: Vec<(String, Vec<CatalogItem>)>,
}
