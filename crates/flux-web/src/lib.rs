//! Documents and messages exchanged with one embedded system web view.
mod api {
    pub mod structs {
        pub mod document;
    }
    pub mod enums {
        pub mod command;
        pub mod event;
    }
    mod implementations {
        mod document;
        mod messages;
    }
}
pub use api::enums::{command::Command, event::Event};
pub use api::structs::document::Document;
