//! Locating and running the OpenAI Codex CLI (`codex`).

/// The structs, one per file.
mod structs {
    pub(super) mod captured_output;
    pub(super) mod codex_cli;
}
/// The code: the methods of the CLI (named as its file), the lookup of the executable, the install
/// options, the parsing of its output, the proxy environment and the captured runs.
mod implementations {
    pub(super) mod codex_cli;
    pub(super) mod command_capture;
    pub(super) mod executable_lookup;
    pub(super) mod install_options;
    pub(super) mod output_parsing;
    pub(super) mod proxy_environment;
}

pub use implementations::codex_cli::CODEX_PATH_ENV;
use implementations::command_capture::run_capture;
use implementations::executable_lookup::{find_in_path, is_executable, standard_dirs};
pub use implementations::install_options::install_commands;
use implementations::output_parsing::first_non_empty_line;
pub use implementations::output_parsing::parse_version_output;
pub(crate) use implementations::proxy_environment::is_proxy_key;
pub use implementations::proxy_environment::{apply_proxy_env, proxy_env_pairs};
use structs::captured_output::CapturedOutput;
pub use structs::codex_cli::CodexCli;
