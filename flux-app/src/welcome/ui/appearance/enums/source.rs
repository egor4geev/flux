use std::sync::Arc;

use flux_plugin::catalog::IndexEntry;
use gpui::SharedString;

/// Where a card's theme comes from.
#[derive(Clone)]
pub(in crate::welcome::ui::appearance) enum Source {
    /// Installed: Flux's own (`None`) or a plugin's.
    Installed(Option<SharedString>),
    /// The catalog's plugin, not installed yet.
    Catalog(Arc<IndexEntry>),
}
