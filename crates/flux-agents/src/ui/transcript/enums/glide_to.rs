use gpui::Pixels;

/// Where a [`Glide`](crate::ui::transcript::Glide) of the conversation goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::transcript) enum GlideTo {
    /// The end: there the list follows new content again.
    End,
    /// A scroll position, an item and the offset into it: an entry revealed, a match.
    Place(usize, Pixels),
}
