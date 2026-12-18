use std::collections::HashMap;

use crate::api::TriggerSub;
use crate::model::automation::TriggerListenerEntry;

#[derive(Default)]
pub(in crate::model::automation) struct SubscriptionRegistry {
    pub(in crate::model::automation) by_plugin: HashMap<String, Vec<TriggerSub>>,
    pub(in crate::model::automation) listeners: Vec<TriggerListenerEntry>,
}
