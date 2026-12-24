//! The catalog index, Marketplace filtering and selection, icon cache and installation progress.

/// The enums, one per file.
mod enums {
    pub(super) mod offer;
    pub(super) mod step;
    pub(super) mod tab;
}
/// The structs, one per file.
mod structs {
    pub(super) mod catalog_state;
    pub(super) mod install_progress;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod catalog_state;
    pub(super) mod counting;
    pub(super) mod icons;
    mod install_progress;
    pub(super) mod installation;
    pub(super) mod labels;
    pub(super) mod listing;
    mod tab;
}

pub(crate) use enums::{offer::Offer, step::Step, tab::Tab};
pub use implementations::counting::{count_in, update_count};
pub(crate) use implementations::icons::index_icon;
pub use implementations::installation::cancel;
pub(crate) use implementations::installation::download_and_inspect;
use implementations::labels::matches;
pub(crate) use implementations::labels::{
    category_label, language_names, readme_body, repository_label, size_label,
};
pub use implementations::listing::*;
pub use structs::catalog_state::Catalog;
pub use structs::install_progress::InstallProgress;
