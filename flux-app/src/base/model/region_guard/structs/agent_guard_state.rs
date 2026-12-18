use std::collections::HashSet;
use std::sync::Weak;
use std::sync::atomic::AtomicBool;

use gpui::EntityId;

use crate::base::model::region_guard::{AgentRules, Refusal, Verdict, Waiter};

pub(in crate::base::model::region_guard) struct AgentGuardState {
    pub(in crate::base::model::region_guard) rules: AgentRules,
    pub(in crate::base::model::region_guard) verdict: Verdict,
    pub(in crate::base::model::region_guard) refusal: Option<Refusal>,
    pub(in crate::base::model::region_guard) working: HashSet<EntityId>,
    pub(in crate::base::model::region_guard) waiters: Vec<Waiter>,
    pub(in crate::base::model::region_guard) stops: Vec<Weak<AtomicBool>>,
}
