use crate::model::parsing::Paths;
use crate::{SourcePlace, TestId};
use std::collections::{HashMap, HashSet};
pub(in crate::model::parsing) struct GoParser {
    pub(in crate::model::parsing) paths: Paths,
    pub(in crate::model::parsing) modules: Vec<(String, std::path::PathBuf)>,
    pub(in crate::model::parsing) active: HashMap<String, HashSet<TestId>>,
    pub(in crate::model::parsing) aborted: HashSet<String>,
    pub(in crate::model::parsing) filtered: bool,
    pub(in crate::model::parsing) places: HashMap<TestId, SourcePlace>,
    pub(in crate::model::parsing) seen: HashSet<String>,
}
