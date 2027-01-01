use flux_dap::Place;

/// How the program is doing after the agent has made it go, or has waited for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StopReport {
    pub(crate) text: String,
    /// The line of the project it stands at, or called from: its code is worth showing.
    pub(crate) place: Option<Place>,
}
