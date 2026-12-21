/// How a video starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoOptions {
    /// Without sound: a GIF, a round message in the feed.
    pub muted: bool,
    /// From the start again at the end.
    pub looped: bool,
}
