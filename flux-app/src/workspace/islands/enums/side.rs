/// The side of the window an island of tool windows sits at; it glides open from the other edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Side {
    Left,
    Bottom,
    Right,
}
