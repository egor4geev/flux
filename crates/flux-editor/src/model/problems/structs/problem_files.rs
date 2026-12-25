use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use crate::model::diagnostics::Problem;

/// The files with problems, by path, each with its problems in the order of the text.
#[derive(Debug, Default)]
pub struct ProblemFiles {
    pub(in crate::model::problems) files: BTreeMap<Arc<Path>, Vec<Problem>>,
}
