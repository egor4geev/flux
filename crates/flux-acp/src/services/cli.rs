//! Locating and running an ACP agent CLI (such as Antigravity CLI `agy`).

/// The structs, one per file.
mod structs {
    pub(super) mod captured_output;
    pub(super) mod cli_executable;
}
/// The code: the methods of the CLI (named as its file), the lookup of the executable, the proxy
/// environment, the captured runs, the parsing of their output and the conversation files.
mod implementations {
    mod cli_executable;
    pub(super) mod command_capture;
    pub(super) mod conversation_files;
    pub(super) mod executable_lookup;
    pub(super) mod output_parsing;
    pub(super) mod proxy_environment;
}

pub(crate) use implementations::command_capture::run_capture;
use implementations::conversation_files::remove_agy_brain_dir;
pub use implementations::executable_lookup::AGY_PATH_ENV;
use implementations::executable_lookup::{find_in_path, is_executable, standard_dirs};
use implementations::output_parsing::first_non_empty_line;
pub use implementations::output_parsing::parse_models_output;
pub use implementations::proxy_environment::{apply_proxy_env, proxy_env_pairs};
pub(crate) use structs::captured_output::CapturedOutput;
pub use structs::cli_executable::Cli;
