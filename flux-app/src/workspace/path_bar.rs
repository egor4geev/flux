//! The line with the path to the file of the tab in sight, under the strip of its area: the folders
//! from the project's root, the file. A click on a folder shows it in the tree. A path too long for
//! the area loses folders from its middle; the name of the file is always there. At its end is the
//! switch of what a file can be seen as: a Markdown file's layouts, an SVG's text and picture. Off
//! with `panels.breadcrumbs`: then only the files with a switch have the line.

/// The structs, one per file.
mod structs {
    pub(super) mod crumb;
}
/// The code: the folders of a path, those that fit, the line itself, the switch at its end.
mod implementations {
    mod crumbs;
    mod fitting;
    mod line;
    mod view_switch;
}

use structs::crumb::Crumb;
