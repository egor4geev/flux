/// A group of pages in the sidebar of Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::frame) enum Group {
    Basics,
    Agents,
    Coding,
    Extensions,
    Flux,
}
