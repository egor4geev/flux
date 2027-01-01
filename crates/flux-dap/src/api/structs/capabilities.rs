use super::exception_filter::ExceptionFilter;

/// What an adapter can do, as far as the window asks for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub conditions: bool,
    pub hits: bool,
    pub messages: bool,
    /// Changing a variable.
    pub set_variable: bool,
    /// The exceptions it can stop at.
    pub exceptions: Vec<ExceptionFilter>,
}
