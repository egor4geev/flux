use std::path::PathBuf;

/// What a media element asked for as it was drawn: what plays while it is on screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Want {
    /// A video: without sound and looped, or with sound (a round message clicked).
    Video { path: PathBuf, loud: bool },
    /// An animation of frames.
    Animation { path: PathBuf, looped: bool },
}
