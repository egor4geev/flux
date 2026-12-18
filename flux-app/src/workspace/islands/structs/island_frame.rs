#[cfg(doc)]
use crate::workspace::islands::IslandGlide;

/// An island's look in this frame ([`IslandGlide::frame`]).
pub(in crate::workspace) struct IslandFrame<K> {
    pub(in crate::workspace) tool: K,
    /// The island has closed: drawn without input until its glide ends.
    pub(in crate::workspace) leaving: bool,
    /// The share of its size it takes, 0 → 1; below 1 it clips its tool.
    pub(in crate::workspace) open: f32,
    /// The tool shown before a switch, and how far its crossfade has come (0 → 1).
    pub(in crate::workspace) replaced: Option<(K, f32)>,
}
