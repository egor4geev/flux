//! Highlighting: query captures → theme scopes → line spans.
//!
//! There are no colors here. The theme (in flux-app) is a list of scopes (`keyword`,
//! `function.method`…). [`HighlightMap`] translates a capture index into a scope index once per
//! language and theme, so there are no string operations per frame.
//!
//! Overlaps are resolved as in tree-sitter-highlight: a capture that comes later in cursor order
//! (by start, then by pattern number) paints its span over the earlier ones. A nested capture
//! overrides the outer one on its own span; for an identical range the later pattern wins (for some
//! languages, the earlier one; see `Precedence`).
//!
//! Embedded documents (injections) are painted over their host, inner ones last. The host's
//! captures of the embedded text — of its content node and of the nodes inside it — are dropped;
//! a capture around it (Markdown's `@text.literal` of a whole code block) stays underneath, and
//! the embedded language's spans paint over it.

/// The structs, one per file.
mod structs {
    pub(super) mod capture;
    pub(super) mod highlight_map;
}
/// The traits, one per file.
mod traits {
    pub(super) mod highlight_maps;
}
/// Type implementations and related functions.
mod implementations {
    pub(super) mod capture_spans;
    mod highlight_map;
    mod highlight_maps;
    pub(super) mod line_spans;
    pub(super) mod scope_lookup;
}

use implementations::capture_spans::FlatSpan;
use implementations::capture_spans::clip;
use implementations::capture_spans::flat_spans;
use implementations::capture_spans::overlay;
pub(crate) use implementations::line_spans::highlight_lines;
use implementations::scope_lookup::resolve;
use structs::capture::Capture;
pub use structs::highlight_map::HighlightMap;
pub use traits::highlight_maps::HighlightMaps;
