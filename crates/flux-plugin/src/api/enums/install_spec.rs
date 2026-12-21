//! How Flux installs a language server that isn't on the machine.

/// How Flux installs a language server that isn't on the machine.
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
    /// `go install <package>@latest`. `{ go = "golang.org/x/tools/gopls", bin = "gopls" }`.
    Go { package: String, bin: String },
    /// `rustup component add <component>`, otherwise `fallback`.
    Rustup {
        component: String,
        fallback: Box<InstallSpec>,
    },
}
