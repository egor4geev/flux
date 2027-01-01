/// Where the end of a run's card was drawn — what has to stop and the answers — and between what
/// edges the chat shows anything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sight {
    pub(crate) top: f32,
    pub(crate) bottom: f32,
    pub(crate) from: f32,
    pub(crate) to: f32,
}
