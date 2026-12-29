use gpui::{Entity, Subscription};

/// Scenario-only global holding the active [`BoardGallery`](flux_board::gallery::BoardGallery)
/// and optional full-screen [`StandaloneBoard`](flux_board::standalone::StandaloneBoard).
pub(crate) struct GalleryPreview {
    pub(crate) view: Entity<flux_board::gallery::BoardGallery>,
    pub(crate) standalone: Option<(
        Entity<flux_board::standalone::StandaloneBoard>,
        Subscription,
    )>,
    pub(crate) _subscription: Subscription,
}
