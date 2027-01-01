use super::super::VariableRow;
use crate::api::*;
use std::collections::{HashMap, HashSet};
#[derive(Default)]
pub(in crate::model::state) struct Tree {
    pub(in crate::model::state) scopes: Option<Vec<Scope>>,
    pub(in crate::model::state) values: HashMap<VariablesRef, Vec<Variable>>,
    pub(in crate::model::state) errors: HashMap<VariablesRef, String>,
    pub(in crate::model::state) waiting: HashSet<VariablesRef>,
    pub(in crate::model::state) finished: HashSet<VariablesRef>,
    pub(in crate::model::state) rows: Vec<VariableRow>,
    pub(in crate::model::state) previous: Vec<VariableRow>,
    pub(in crate::model::state) watches: HashMap<String, Result<Evaluation, String>>,
    pub(in crate::model::state) roots: Vec<VariableRow>,
}
