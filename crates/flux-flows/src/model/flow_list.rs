//! What a row of the automations' list says: when the flow starts and how it is doing.

/// The enums, one per file.
mod enums {
    pub(super) mod status_tone;
}
/// The structs, one per file.
mod structs {
    pub(super) mod flow_status;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod schedule;
    pub(super) mod status;
}

pub(crate) use enums::status_tone::StatusTone;
pub(crate) use implementations::schedule::{flow_start_label, timer_label, weekday_label};
pub(crate) use implementations::status::flow_status;
pub(crate) use structs::flow_status::FlowStatus;
