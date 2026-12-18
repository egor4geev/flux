//! When a language server is wanted in a project (API 0.4 `activation`).

/// When a language server is wanted in a project (API 0.4 `activation`): one of `files` is in the
/// project's root or in the folder of the nearest `package.json` above the file, or one of
/// `dependencies` is among that `package.json`'s `dependencies`, `devDependencies` or
/// `peerDependencies`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActivationSpec {
    /// Patterns of file names, as `file-patterns` (`eslint.config.*`, `.eslintrc*`); no braces.
    pub files: Vec<String>,
    /// npm package names; `*`, `?`, `[…]` match within a part (`@tailwindcss/*`).
    pub dependencies: Vec<String>,
}
