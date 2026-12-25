/// How a status line is colored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatusTone {
    Quiet,
    Good,
    Waiting,
    Bad,
}
