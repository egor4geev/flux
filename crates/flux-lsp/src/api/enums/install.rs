//! Sources for installing a language server.

/// Where a server comes from when Flux installs it ([`crate::install`]).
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
    /// `go install package@latest` (needs Go).
    GoInstall { package: String, bin: String },
    /// `rustup component add component` (needs rustup), otherwise `fallback`.
    Rustup {
        component: String,
        fallback: Box<Install>,
    },
}
