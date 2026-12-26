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
mod services {
    pub mod structs {
        pub mod native_page;
        #[cfg(windows)]
        pub(crate) mod windows_page;
    }
    pub mod enums {
        pub mod page_notice;
    }
    pub mod implementations {
        pub(crate) mod isolation;
        #[cfg(target_os = "macos")]
        pub(crate) mod mac;
        pub mod native_page;
        #[cfg(windows)]
        pub(crate) mod windows;
    }
}
pub use services::enums::page_notice::PageNotice;
pub use services::structs::native_page::NativePage;
