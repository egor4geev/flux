use std::path::PathBuf;

use crate::{EditProposal, Question};

#[derive(Debug, Clone, PartialEq)]
pub enum PendingKind {
    Tool,
    Edit(EditProposal),
    Questions(Vec<Question>),
    Plan { plan: String, path: Option<PathBuf> },
}
