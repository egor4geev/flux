//! The line with the path to the file of the tab in sight, under the strip of its area: the folders
//! from the project's root, the file. A click on a folder shows it in the tree. A path too long for
//! the area loses folders from its middle; the name of the file is always there. Off with
//! `panels.breadcrumbs`.

/// The structs, one per file.
mod structs {
    pub(super) mod crumb;
}
/// The code: the folders of a path, those that fit, the line itself.
mod implementations {
    mod crumbs;
    mod fitting;
    mod line;
}

use structs::crumb::Crumb;
