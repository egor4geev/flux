/// What «Status in Flux» shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::frame) enum Screen {
    /// The email to confirm.
    Address,
    /// The code from the email.
    Code,
    /// The status there is.
    Status,
}
