/// The current match of the search is to come into sight: its item is on its way there, and the
/// item may be taller than the view.
#[derive(Debug, Clone, Copy)]
pub(in crate::ui::transcript) struct MatchSeek {
    /// The transcript's draw the item was brought in: the match is measured in a later one.
    pub(in crate::ui::transcript) frame: u64,
    /// The view glides to the match rather than jumping.
    pub(in crate::ui::transcript) glide: bool,
    /// How many more draws to wait for it: a match in a part that isn't drawn has no place.
    pub(in crate::ui::transcript) tries: u8,
}
