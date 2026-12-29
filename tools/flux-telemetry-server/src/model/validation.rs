//! Strict telemetry batch validation and event classification.

mod enums {
    pub(super) mod event_category;
    pub(super) mod validation_error;
}

mod structs {
    pub(super) mod validated_batch;
    pub(super) mod validated_event;
}

mod implementations {
    pub(super) mod event_kind;
    mod metadata;
    pub(super) mod validation;
    mod validation_error;
}

pub use enums::event_category::EventCategory;
pub use enums::validation_error::ValidationError;
pub use implementations::event_kind::{arch_as_str, event_category, event_kind_as_str, os_as_str};
pub use implementations::validation::{
    is_valid_app_version, parse_uuid_v4, validate_batch, MAX_EVENTS_PER_BATCH,
};
pub use structs::validated_batch::ValidatedBatch;
pub use structs::validated_event::ValidatedEvent;
