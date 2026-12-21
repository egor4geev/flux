use crate::services::region::Location;

pub(in crate::services::region) struct Service {
    pub(in crate::services::region) url: &'static str,
    pub(in crate::services::region) parse: fn(&str) -> Option<Location>,
}
