use flux_agent::region::RouteKey;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::base::model::region_guard) struct AgentRules {
    pub(in crate::base::model::region_guard) active: bool,
    pub(in crate::base::model::region_guard) countries: Vec<String>,
    pub(in crate::base::model::region_guard) route: RouteKey,
    pub(in crate::base::model::region_guard) process_names: Vec<String>,
}
