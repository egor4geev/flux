/// What is on its way to the server or to the disk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::frame) enum Operation {
    /// The code is asked for.
    Request,
    /// The code is checked.
    Confirm,
    /// The status leaves this computer.
    Unlink,
}
