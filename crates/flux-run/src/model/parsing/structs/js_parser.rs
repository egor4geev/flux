use crate::model::parsing::Paths;

/// Vitest and Jest share the assertion report. Their verbose streams differ.
pub(in crate::model::parsing) struct JsParser {
    pub(in crate::model::parsing) paths: Paths,
    pub(in crate::model::parsing) vitest: bool,
    pub(in crate::model::parsing) filtered: bool,
    /// What the run was asked for; empty — what its command says.
    pub(in crate::model::parsing) asked: Vec<crate::TestId>,
    pub(in crate::model::parsing) suite: Option<String>,
    pub(in crate::model::parsing) failed_suites: bool,
    pub(in crate::model::parsing) located: bool,
    pub(in crate::model::parsing) error: Option<crate::TestId>,
    pub(in crate::model::parsing) broken: std::collections::HashSet<String>,
    pub(in crate::model::parsing) groups: Vec<String>,
}
