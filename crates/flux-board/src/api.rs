//! Host integration contracts: window-logical stage geometry, surface lifecycle, and board events.

pub mod gallery;
pub mod standalone;
mod enums {
    pub mod board_host_event;
    pub mod surface_mode;
}
mod structs {
    pub mod board_point;
    pub mod board_question;
    pub mod logical_rect;
    pub mod surface_geometry;
    pub mod surface_key;
}
mod implementations {
    mod logical_rect;
    mod surface_geometry;
}

pub use enums::board_host_event::BoardHostEvent;
pub use enums::surface_mode::SurfaceMode;
pub use structs::board_point::BoardPoint;
pub use structs::board_question::BoardQuestion;
pub use structs::logical_rect::LogicalRect;
pub use structs::surface_geometry::SurfaceGeometry;
pub use structs::surface_key::SurfaceKey;
