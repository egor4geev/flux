//! What project search asks the workspace to open or focus.

/// The events that project search emits.
mod enums {
    pub(super) mod project_search_event;
}

pub(crate) use enums::project_search_event::ProjectSearchEvent;
