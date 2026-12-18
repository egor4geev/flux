use gpui::Hsla;

use crate::base::icons::IconName;
use crate::flows::model::catalog::CatalogTemplate;

/// One draggable / pickable block entry shown in the Blocks tab and the `+ Block` picker.
#[derive(Debug, Clone)]
pub(crate) struct CatalogItem {
    /// Stable identifier used for GPUI element IDs, drag payloads, and UI scenarios.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub source: String,
    pub icon: IconName,
    pub color: Hsla,
    pub is_trigger: bool,
    pub template: CatalogTemplate,
}
