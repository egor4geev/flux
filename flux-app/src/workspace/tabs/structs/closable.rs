/// The tabs the commands of a strip close, by their places in the window's list: never a pinned
/// one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Closable {
    pub(in crate::workspace) others: Vec<usize>,
    pub(in crate::workspace) to_the_right: Vec<usize>,
    pub(in crate::workspace) all: Vec<usize>,
}
