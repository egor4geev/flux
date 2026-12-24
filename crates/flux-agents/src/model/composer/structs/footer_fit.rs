/// What the row under the field shows at its width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FooterFit {
    pub(crate) agent: bool,
    /// The model by its name; else its icon alone.
    pub(crate) model: bool,
    /// The model with its version; else its family.
    pub(crate) version: bool,
    pub(crate) effort: bool,
    pub(crate) mode: bool,
    pub(crate) percent: bool,
    pub(crate) chevrons: bool,
}
