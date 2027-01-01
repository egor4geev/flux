//! Sources for installing a language server or a debug adapter.

use std::collections::BTreeMap;

/// Where a server or an adapter comes from when Flux installs it ([`crate::install`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Install {
    /// npm packages (the server first, then what it needs, e.g. `typescript`), installed with a
    /// Node.js that Flux downloads for itself; `bin` — the executable in `node_modules/.bin`.
    Npm { packages: Vec<String>, bin: String },
    /// A binary from the latest GitHub release of `repo`. `asset` — the file name for this machine,
    /// with `{arch}` (`aarch64`, `x86_64`) and `{tag}` (the release tag) filled in; an archive
    /// (`.tar.gz`, `.tar.xz`, `.zip`, `.gz`) or the binary itself. `bin` — its name inside.
    GitHubRelease {
        repo: String,
        asset: String,
        bin: String,
    },
    /// The latest GitHub release of `repo`, unpacked whole. `assets` — the archive for each system
    /// (`macos-aarch64`, `windows-x86_64`; `any` — one for all of them) with `{tag}` and
    /// `{version}` (the tag without its `v`) filled in; `entry` — the file in it that is started.
    GitHubArchive {
        repo: String,
        assets: BTreeMap<String, String>,
        entry: String,
    },
    /// A pure Python package (`*-none-any.whl`) from PyPI, the newest one the project's Python
    /// runs; `entry` — the file or the folder in it that is started.
    PyPi { package: String, entry: String },
    /// `go install package@latest` (needs Go).
    GoInstall { package: String, bin: String },
    /// `rustup component add component` (needs rustup), otherwise `fallback`.
    Rustup {
        component: String,
        fallback: Box<Install>,
    },
}
