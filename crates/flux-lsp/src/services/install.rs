//! Installing language servers that are not on the machine, into Flux's own directory: npm
//! packages with a Node.js downloaded for them, GitHub release binaries and whole archives, packages
//! of PyPI, `go install`, rustup components. Debug adapters are installed the same way ([`tool`]).
//! Blocking — run off the UI thread.
//!
//! The directory ([`set_dir`]; the app uses `~/Library/Application Support/flux/servers`):
//!
//! ```text
//! node/                                  Node.js for the npm servers (official build, SHA-256 checked)
//! pyright/node_modules/.bin/…            an npm server: its own prefix
//! ruff/bin/ruff                          a binary server (GitHub release, go install)
//! shellcheck/bin/shellcheck              a tool a server runs (bash-language-server)
//! js-debug/js-debug/src/…                an archive unpacked whole (a debug adapter)
//! debugpy-1.8.21/debugpy/…               a Python package, an older one for an old Python
//! <name>/install.json                    what is installed there: version, source
//! .locks/<name>                          an install in progress (its pid): others wait for it
//! .tmp/                                  installs in progress, moved into place with one rename
//! .npm-cache/                            npm's download cache
//! ```
//!
//! Downloads go through the system `curl`, only over HTTPS, archives through `tar`, `gunzip` and
//! `unzip`, checksums through `shasum` — all part of macOS — so the crate needs no HTTP or TLS stack of its own.
//! Node.js is Flux's own even when the user has one: a version manager may switch the user's
//! Node.js per project, and servers installed by one npm may not run on another Node.js.

/// The enums, one per file.
mod enums {
    pub(super) mod source;
}
/// The structs, one per file.
mod structs {
    pub(super) mod finished;
    #[cfg(test)]
    pub(super) mod fixture;
    pub(super) mod installer;
    pub(super) mod lock;
    pub(super) mod node_paths;
    pub(super) mod progress;
    pub(super) mod sources;
    pub(super) mod staging;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod archives;
    pub(super) mod checksums;
    pub(super) mod commands;
    mod downloads;
    pub(super) mod executables;
    mod finished;
    #[cfg(test)]
    mod fixture;
    pub(super) mod installation;
    pub(super) mod installed_servers;
    pub(super) mod installer;
    mod lock;
    pub(super) mod lock_expiry;
    pub(super) mod manifest;
    mod node_paths;
    pub(super) mod python_packages;
    pub(super) mod releases;
    mod sources;
    mod staging;
    pub(super) mod tools;
    pub(super) mod whole_archives;
}

pub use enums::source::Source;
use implementations::archives::find_binary;
use implementations::archives::make_executable;
use implementations::archives::unpack;
#[cfg(test)]
use implementations::checksums::certutil_hash;
#[cfg(all(test, unix))]
use implementations::checksums::sha256;
use implementations::checksums::verify_sha256;
use implementations::commands::POLL;
use implementations::executables::find_tool;
use implementations::executables::is_executable;
use implementations::executables::last_line;
use implementations::executables::npm_command;
use implementations::executables::prepend_path;
use implementations::executables::program_name;
pub use implementations::installation::CANCELED;
pub use implementations::installation::NEEDS_GO;
pub use implementations::installation::NEEDS_PYTHON;
use implementations::installation::NO_DIRECTORY;
pub use implementations::installation::NO_INSTALLER;
pub use implementations::installation::OFFLINE;
pub use implementations::installation::UNSUPPORTED;
pub use implementations::installation::check;
use implementations::installation::check_recipe;
pub use implementations::installation::install;
#[cfg(test)]
use implementations::installation::tests::config;
pub use implementations::installation::uninstall;
pub use implementations::installation::update;
use implementations::installed_servers::command_path;
pub use implementations::installed_servers::dir;
pub(crate) use implementations::installed_servers::installed_command;
pub(crate) use implementations::installed_servers::installed_dir;
use implementations::installed_servers::installed_in;
pub(crate) use implementations::installed_servers::node_bin_for;
use implementations::installed_servers::package_name;
use implementations::installed_servers::recipe_entry;
use implementations::installed_servers::recipe_key;
pub use implementations::installed_servers::set_dir;
pub use implementations::installed_servers::source;
pub(crate) use implementations::installed_servers::tool_dirs;
use implementations::installer::WINDOWS;
use implementations::lock_expiry::lock_is_stale;
use implementations::manifest::write_manifest;
pub use implementations::python_packages::PythonVersion;
use implementations::python_packages::find_python;
use implementations::python_packages::package_home;
use implementations::releases::asset_digest;
use implementations::releases::expand_asset;
use implementations::releases::find_asset;
use implementations::releases::github_arch;
use implementations::releases::go_tags;
use implementations::releases::latest_lts;
use implementations::releases::module_version;
use implementations::releases::node_archive;
use implementations::releases::node_platform;
use implementations::releases::shasum_for;
use implementations::releases::system;
use implementations::releases::windows_asset;
use implementations::tools::entry_in;
pub use implementations::tools::installed_tool;
use implementations::tools::is_there;
pub use implementations::tools::node;
pub use implementations::tools::tool;
pub use implementations::tools::tool_dir;
pub use implementations::tools::tool_for_python;
use implementations::tools::tool_homes;
use structs::finished::Finished;
#[cfg(test)]
use structs::fixture::Fixture;
use structs::installer::Installer;
use structs::lock::Lock;
use structs::node_paths::NodePaths;
pub use structs::progress::Progress;
use structs::sources::Sources;
use structs::staging::Staging;
