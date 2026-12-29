use std::path::PathBuf;

/// One project choice in the gallery's Project filter dropdown.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GalleryProjectOption {
    /// Canonical project path when known, used to distinguish same-named projects in different dirs.
    pub path: Option<PathBuf>,
    /// Base project display name.
    pub name: String,
    /// Disambiguated menu label (equals `name` when unique, includes parent folder when duplicated).
    pub label: String,
}
