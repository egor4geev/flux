//! How Flux installs a language server or a debug adapter that isn't on the machine.

use std::collections::BTreeMap;

/// How Flux installs a language server or a debug adapter that isn't on the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallSpec {
    /// npm packages (the server first, then what it needs), with a Node.js of Flux's own;
    /// `bin` — the executable in `node_modules/.bin`. `{ npm = ["pyright"], bin = "pyright-langserver" }`.
    Npm { packages: Vec<String>, bin: String },
    /// A binary from the latest GitHub release of `repo`; `asset` with `{arch}` (`aarch64`,
    /// `x86_64`) and `{tag}`; `bin` — its name inside an archive.
    /// `{ github = "astral-sh/ruff", asset = "ruff-{arch}-apple-darwin.tar.gz", bin = "ruff" }`.
    GitHub {
        repo: String,
        asset: String,
        bin: String,
    },
    /// The latest GitHub release of `repo`, unpacked whole (API 0.13): `assets` — the archive for
    /// each system, by its name (`macos-aarch64`, `windows-x86_64`, `any`), with `{tag}` and
    /// `{version}` (the tag without its `v`); `entry` — the file in it that is started.
    /// `{ github = "vadimcn/codelldb", assets = { macos-aarch64 = "codelldb-darwin-arm64.vsix" }, entry = "extension/adapter/codelldb" }`.
    GitHubArchive {
        repo: String,
        assets: BTreeMap<String, String>,
        entry: String,
    },
    /// A pure Python package from PyPI (API 0.13); `entry` — the file or the folder in it that is
    /// started. `{ pypi = "debugpy", entry = "debugpy/adapter" }`.
    PyPi { package: String, entry: String },
    /// `go install <package>@latest`. `{ go = "golang.org/x/tools/gopls", bin = "gopls" }`.
    Go { package: String, bin: String },
    /// `rustup component add <component>`, otherwise `fallback`.
    Rustup {
        component: String,
        fallback: Box<InstallSpec>,
    },
}
