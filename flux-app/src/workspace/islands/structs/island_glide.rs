use std::time::Instant;

/// An island of tool windows opening, closing and changing its tool (`crate::base::motion`): the share
/// of its size it takes glides with `SMOOTH` from wherever it was; the tool it showed stays —
/// drawn without input — while it glides closed; after a switch, the tool shown before fades out
/// over the new one, the size as it was. The focus never waits: it moves when the tool does.
pub(in crate::workspace) struct IslandGlide<K> {
    /// What the island showed in the last frame (`None`: closed); unset before the first frame,
    /// which shows the island as it is.
    pub(in crate::workspace::islands) shown: Option<Option<K>>,
    /// The glide of its share of the size: from, to, since when.
    pub(in crate::workspace::islands) from: f32,
    pub(in crate::workspace::islands) to: f32,
    pub(in crate::workspace::islands) since: Instant,
    /// The tool drawn while the island glides closed.
    pub(in crate::workspace::islands) leaving: Option<K>,
    /// The tool shown before a switch, and when it happened.
    pub(in crate::workspace::islands) replaced: Option<(K, Instant)>,
}
