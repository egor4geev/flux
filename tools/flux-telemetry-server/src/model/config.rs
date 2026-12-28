//! Runtime server configuration loaded from environment variables.

mod structs {
    pub(super) mod server_config;
}

mod implementations {
    mod server_config;
}

pub use structs::server_config::ServerConfig;
