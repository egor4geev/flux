/// The labels of the row under the field, in characters: what has to fit there. An absent choice
/// is `None`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FooterWords {
    pub(crate) agent: Option<usize>,
    /// The model with its version, its family alone ("Opus 5.5" and "Opus"), the effort.
    pub(crate) model: usize,
    pub(crate) family: usize,
    pub(crate) effort: usize,
    pub(crate) mode: Option<usize>,
    /// The mode checks nothing: its label is the last to go.
    pub(crate) danger: bool,
    pub(crate) percent: bool,
    /// How many round buttons the corner has.
    pub(crate) buttons: usize,
}
