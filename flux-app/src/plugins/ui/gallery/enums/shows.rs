/// What the viewer shows of an item.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::plugins::ui::gallery) enum Shows {
    /// The full size, a video's file: nothing to wait for.
    Full,
    /// A picture's square (`path` — its own small picture; else its preview blurred): its full
    /// size is asked for (`asked`) once it is in sight, with a spinner until it comes.
    Small { path: bool, asked: bool },
    /// A video not downloaded: its poster, its file asked for once it is in sight.
    Poster { asked: bool },
}
