use crate::base::model::region_guard::{Check, Failure};

#[derive(Debug, Clone)]
pub(in crate::base::model::region_guard) enum RouteOutcome {
    Checking,
    Answered(Result<Check, Failure>),
}
