/// Which half of a cell the mouse is over: selecting from the right half of a cell starts after
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}
