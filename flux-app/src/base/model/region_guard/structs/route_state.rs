use gpui::Task;

use crate::base::model::region_guard::RouteOutcome;

pub(in crate::base::model::region_guard) struct RouteState {
    pub(in crate::base::model::region_guard) outcome: RouteOutcome,
    pub(in crate::base::model::region_guard) check: Option<Task<()>>,
    pub(in crate::base::model::region_guard) generation: u64,
    pub(in crate::base::model::region_guard) timer: Option<Task<()>>,
}
