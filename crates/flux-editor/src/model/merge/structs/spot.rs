/// Where the user is among the blocks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spot {
    /// The block, or the next one after the place.
    pub index: usize,
    /// On the block itself, not before it.
    pub on: bool,
}
