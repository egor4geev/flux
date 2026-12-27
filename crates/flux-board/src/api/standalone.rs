//! Public contracts for standalone full-screen board viewing without chat (3.3).

mod enums {
    pub mod standalone_chat_target;
    pub mod standalone_event;
    pub mod standalone_refresh_status;
}
mod structs {
    pub mod standalone_page_bounds;
}

pub use enums::standalone_chat_target::StandaloneChatTarget;
pub use enums::standalone_event::StandaloneEvent;
pub use enums::standalone_refresh_status::StandaloneRefreshStatus;
pub use structs::standalone_page_bounds::StandalonePageBounds;
