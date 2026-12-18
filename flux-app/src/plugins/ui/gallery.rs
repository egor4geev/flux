//! A plugin's gallery (API 0.5, FluxGram part 3): the `gallery` element — pictures in a grid of
//! squares under their groups' headings ("November 2026"), as a chat's photos and videos by month.
//! Three to five squares a row by the width, small gaps; it takes the height left, as a tree does,
//! and scrolls by itself — in a dialog too: a dialog with a gallery is as tall as it may be
//! (`PluginView::fills_dialog`); in a Settings block it has [`NATURAL_HEIGHT`].
//!
//! Only the rows on screen (and a little around them) are drawn: the grid is laid out as rows of
//! known heights, and the scroll offset picks the ones in sight. Each square is drawn as the
//! conversation's pictures are (`plugins::conversation::render_picture`: the preview, the progress,
//! the label, the ▶). A click on a picture (not a video's, `play`) opens it at once in Flux's
//! media viewer with the gallery's pictures and videos around it (FluxGram part 5, as the feed's
//! pictures): its full size (`full`) when it is there; else the square's own picture (`path`, or
//! the clicked one's preview made large and blurred) with a spinner, and `activated(key)` goes to
//! the plugin, which downloads the full size — the gallery coming again with the item's `full`
//! swaps the viewer to it. A picture the user arrows to in the viewer does the same when it comes
//! into sight. A video (`video`, FluxGram part 4) has its length in the corner and opens in the
//! viewer, where it plays; one not downloaded opens at once on its poster with a spinner, goes to
//! the plugin as `activated(key)`, and plays when the gallery comes again with its file. A `play`
//! picture's click is `activated(key)`. The squares on screen go to the plugin as
//! `visible(first, last)` (their keys), at most every [`VISIBLE_EVERY`] while scrolling and once
//! more when it settles; within a screen of the end, `load-older` while `more` is `more` (once per
//! state of it).
//!
//! Nothing here asks for frames by itself: an idle gallery draws nothing.
//!
//! [`NATURAL_HEIGHT`]: implementations::gallery_view::NATURAL_HEIGHT
//! [`VISIBLE_EVERY`]: implementations::gallery_view::VISIBLE_EVERY

/// The enums, one per file.
mod enums {
    pub(super) mod gallery_event;
    pub(super) mod row;
    pub(super) mod shows;
}
/// The structs, one per file.
mod structs {
    pub(super) mod gallery_view;
    pub(super) mod grid;
    pub(super) mod viewer;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod gallery_view;
    pub(super) mod grid;
}

pub use enums::gallery_event::GalleryEvent;
use enums::row::Row;
use enums::shows::Shows;

use implementations::grid::{GAP, INSET};
pub use structs::gallery_view::Gallery;
use structs::grid::Grid;
use structs::viewer::Viewer;
