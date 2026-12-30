use crate::api::TargetKind;

/// Something in the text that can be run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::model::targets) struct Found {
    /// Its first and last lines, from 0.
    pub(in crate::model::targets) line: usize,
    pub(in crate::model::targets) end: usize,
    pub(in crate::model::targets) kind: TargetKind,
    pub(in crate::model::targets) name: String,
    /// The names down to the test; empty for what is no test and for the whole file.
    pub(in crate::model::targets) path: Vec<String>,
    /// The runner passes it by unless asked.
    pub(in crate::model::targets) ignored: bool,
    /// Not everything inside has its name in the text: of a test the runner makes several, each with
    /// a name of its own inside of this one; a group has tests made by macros or in other files.
    pub(in crate::model::targets) has_cases: bool,
}
