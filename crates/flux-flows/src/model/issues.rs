//! What keeps an automation from working as drawn: a block without a wire, an empty prompt, a broken schedule. The
//! window lists them by the flow's name, on the block and in its settings.

/// The enums, one per file.
mod enums {
    pub(super) mod flow_issue_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod flow_issue;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod checks;
    mod flow_issue;
}

pub(crate) use enums::flow_issue_kind::FlowIssueKind;
pub(crate) use implementations::checks::flow_issues;
pub(crate) use structs::flow_issue::FlowIssue;
