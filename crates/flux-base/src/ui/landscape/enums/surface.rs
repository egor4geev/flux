/// A screen a landscape stands behind; each has its own composition, height and strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Surface {
    /// The start page: a panorama over the task, with birds.
    Start,
    /// A chat with nothing sent yet.
    NewChat,
    /// The middle of the window with no tab open: a low silhouette at the bottom.
    EmptyEditor,
    /// The head of What's New.
    WhatsNew,
    /// A list of things with none chosen (private notes).
    EmptyList,
    /// The steps of the first run: near layers move faster than far ones.
    FirstRun,
    /// About Flux: the logo over a ridge.
    About,
    /// A small picture: a scene or a palette to choose.
    Card,
}
