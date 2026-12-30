use crate::run::model::tabs::RunTab;

/// The tabs of the run panel in the order they were opened.
#[derive(Debug, Default)]
pub(crate) struct RunTabs {
    pub(in crate::run::model::tabs) list: Vec<RunTab>,
    pub(in crate::run::model::tabs) active: Option<u64>,
    pub(in crate::run::model::tabs) opened: u64,
}
