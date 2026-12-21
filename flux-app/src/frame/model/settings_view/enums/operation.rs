#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::frame) enum Operation {
    Install,
    Update,
    Delete,
}
