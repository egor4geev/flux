/// Formatted "data as of …" label and staleness flag (stale when ≥ 3 days old).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GalleryDataFreshness {
    /// Card subtitle form, e.g. `"data as of yesterday"` / `"данные на вчера"`.
    pub label: String,
    /// Compact table-column form, e.g. `"yesterday"` / `"вчера"`.
    pub short_label: String,
    /// True when the data is at least 3 days old (shown with a subtle warning dot, not red text).
    pub stale: bool,
}
