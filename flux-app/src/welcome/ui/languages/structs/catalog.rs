use std::sync::Arc;

use flux_plugin::catalog::Index;

use crate::welcome::ui::languages::Language;

/// The languages of the catalog's index, with the index they were read from.
pub(in crate::welcome::ui::languages) struct Catalog {
    pub(in crate::welcome::ui::languages) index: Arc<Index>,
    pub(in crate::welcome::ui::languages) languages: Vec<Language>,
}
