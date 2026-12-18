//! Which language server serves which files, and how to start it. The configs come from the
//! language plugins (stage 8.3: `[[language-servers]]` of their manifests, turned into a
//! [`ServerConfig`] by the application), with the user's settings over them (part 10.5:
//! [`with_user_settings`]); this module picks the servers of a file and finds their executables.

/// The structs, one per file.
mod structs {
    pub(super) mod activation;
    pub(super) mod launch;
    pub(super) mod server_config;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod activation;
    pub(super) mod executable_search;
    pub(super) mod launch_settings;
    pub(super) mod package_detection;
    mod server_config;
    pub(super) mod server_selection;
    pub(super) mod user_settings;
}

pub use crate::api::Install;
use implementations::executable_search::is_executable;
pub use implementations::executable_search::search_path;
pub(crate) use implementations::executable_search::search_path_env;
pub use implementations::launch_settings::ROOT;
pub use implementations::launch_settings::ROOT_URI;
pub use implementations::launch_settings::SERVER_DIR;
pub(crate) use implementations::launch_settings::launch;
pub(crate) use implementations::launch_settings::settings_section;
pub use implementations::launch_settings::workspace_settings;
use implementations::package_detection::dependency_matches;
pub use implementations::package_detection::package_dir;
pub use implementations::server_selection::server_for_path;
pub use implementations::server_selection::servers_for_path;
pub use implementations::user_settings::deep_merge;
pub use implementations::user_settings::differs_only_in_settings;
pub use implementations::user_settings::with_user_settings;
pub use structs::activation::Activation;
pub(crate) use structs::launch::Launch;
pub use structs::server_config::ServerConfig;
