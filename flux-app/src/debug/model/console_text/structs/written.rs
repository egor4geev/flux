/// How far the console has been written to the screen: the next time only what is new goes there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Written {
    /// The last line there, by its number.
    pub(in crate::debug::model::console_text) line: u64,
    /// So many bytes of it.
    pub(in crate::debug::model::console_text) bytes: usize,
    /// Something is on the screen: the next line begins under it.
    pub(in crate::debug::model::console_text) begun: bool,
}
