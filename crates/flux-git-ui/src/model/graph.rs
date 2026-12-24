//! The commit graph of the log: every commit is a node on a lane, its first parent goes on in the same lane, merges and
//! branch points are curves between neighbouring rows. A lane keeps its place while something waits in it, so parallel
//! branches are straight lines; a lane that has ended is free for the next branch. The color is the lane's.
//!
//! The layout goes row by row over commits in `--date-order` (a commit before its parents), so a page
//! of the log continues from the lanes the previous page left open: `extend(a); extend(b)` lays out
//! the same as `extend(a + b)`. Each row keeps its segments in two halves: from the row's top edge to
//! its node's level (the lanes that end in it) and from the node down to the bottom edge (to the parents). The bottom
//! edge of a row and the top edge of the next one have the same lanes.

/// The structs, one per file.
mod structs {
    pub(super) mod graph_layout;
    pub(super) mod graph_row;
    pub(super) mod segment;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod graph_layout;
    pub(super) mod graph_painting;
}

pub use implementations::graph_painting::{cell_width, dot, render_cell};
pub use structs::graph_layout::GraphLayout;
pub use structs::graph_row::GraphRow;
pub use structs::segment::Segment;
