use std::time::SystemTime;

pub(in crate::services::transcript) struct Turn {
    pub(in crate::services::transcript) started: Option<SystemTime>,
    pub(in crate::services::transcript) last: Option<SystemTime>,
    pub(in crate::services::transcript) answered: bool,
    pub(in crate::services::transcript) interrupted: bool,
}
