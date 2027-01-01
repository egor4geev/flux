/// The debugging of the capsule's configuration.
pub(crate) struct DebuggedHere {
    /// For the pill: a word, and the line when the program stands at one.
    pub(crate) words: String,
    /// The whole of it, for the pill's tooltip.
    pub(crate) about: String,
    /// The program stands: it can go on.
    pub(crate) stands: bool,
    /// The program is there, running or not: it can be begun anew.
    pub(crate) launched: bool,
    /// The program is somebody else's: it is left, not stopped.
    pub(crate) attached: bool,
}
