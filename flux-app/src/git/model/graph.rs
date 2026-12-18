//! The commit graph of the log (part E of stage 6.3), as JetBrains draws it: every commit is a node
//! on a lane, its first parent continues on the same lane (the same color), merges and branch points
//! are diagonals between neighbouring rows, and lanes that end close up — the graph stays narrow.
//!
//! The layout goes row by row over commits in `--date-order` (a commit before its parents), so a page
//! of the log continues from the lanes the previous page left open: `extend(a); extend(b)` lays out
//! the same as `extend(a + b)`. Each row keeps its segments in two halves: from the row's top edge to
//! its node's level (lanes move in here — they close up after a lane ended) and from the node down to
//! the bottom edge (to the parents). The bottom edge of a row and the top edge of the next one have
//! the same lanes.

/// The structs, one per file.
mod structs {
    pub(super) mod graph_layout;
    pub(super) mod graph_row;
    pub(super) mod lane;
    pub(super) mod segment;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod graph_layout;
    pub(super) mod graph_painting;
}

pub use implementations::graph_painting::render_cell;
pub use structs::graph_layout::GraphLayout;
pub use structs::graph_row::GraphRow;
pub use structs::segment::Segment;

use structs::lane::Lane;
