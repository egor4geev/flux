use std::collections::HashSet;

/// The plugins' keys looked at so far: bound, or found taken or invalid (gpui can't unbind keys:
/// a plugin's keys are bound once per launch, their handlers ignore a plugin that is off, and a
/// restart doesn't repeat the warnings).
#[derive(Default)]
pub(in crate::plugins::model::store) struct BoundKeys(
    pub(in crate::plugins::model::store) HashSet<String>,
);
