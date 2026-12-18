use gpui::Hsla;

use crate::flows::view::catalog::CatalogItem;

/// Cached grouped block catalog avoiding per-render disk reads of plugin tool schemas.
pub(in crate::flows::ui::editor) struct CatalogCacheEntry {
    pub(in crate::flows::ui::editor) plugin_gen: u64,
    pub(in crate::flows::ui::editor) lang: &'static str,
    pub(in crate::flows::ui::editor) accent: Hsla,
    pub(in crate::flows::ui::editor) island: Hsla,
    pub(in crate::flows::ui::editor) groups: Vec<(String, Vec<CatalogItem>)>,
}
