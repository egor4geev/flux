use crate::model::parsing::Paths;
use std::collections::{HashMap, HashSet};

pub(in crate::model::parsing) struct NodeParser {
    pub(in crate::model::parsing) paths: Paths,
    pub(in crate::model::parsing) groups: HashMap<String, Vec<String>>,
    pub(in crate::model::parsing) scopes: HashSet<String>,
    pub(in crate::model::parsing) filtered: bool,
    pub(in crate::model::parsing) complete: bool,
}
