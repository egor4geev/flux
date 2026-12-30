use crate::TestId;
use crate::model::parsing::Paths;
use std::collections::{HashMap, HashSet};
pub(in crate::model::parsing) struct PytestParser {
    pub(in crate::model::parsing) paths: Paths,
    pub(in crate::model::parsing) rootdir: Option<std::path::PathBuf>,
    pub(in crate::model::parsing) filtered: bool,
    pub(in crate::model::parsing) cases: HashMap<String, HashMap<String, TestId>>,
    pub(in crate::model::parsing) scopes: HashSet<String>,
    pub(in crate::model::parsing) planned: Option<usize>,
}
