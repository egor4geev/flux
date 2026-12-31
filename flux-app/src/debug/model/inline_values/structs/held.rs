/// A variable of the frame in front.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held<'a> {
    pub(crate) name: &'a str,
    pub(crate) value: &'a str,
    /// Its type as the debugger calls it.
    pub(crate) kind: Option<&'a str>,
    /// Not what it was at the stop before.
    pub(crate) changed: bool,
}
