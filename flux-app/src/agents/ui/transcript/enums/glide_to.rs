use gpui::Pixels;

/// Where a [`Glide`](crate::agents::ui::transcript::Glide) of the conversation goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::agents::ui::transcript) enum GlideTo {
    /// The end: there the list follows new content again.
    End,
    /// A scroll position, an item and the offset into it: an entry revealed, a match.
    Place(usize, Pixels),
}
