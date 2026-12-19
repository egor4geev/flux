use std::time::Instant;

pub(in crate::base::ui::motion) struct Unfold<K> {
    pub(in crate::base::ui::motion) key: K,
    pub(in crate::base::ui::motion) opened: Instant,
    /// When the folder's rows came into view, and where they are — `None` until they have (a
    /// folder read in the background shows its rows later).
    pub(in crate::base::ui::motion) rows: Option<(Instant, std::ops::Range<usize>)>,
}
