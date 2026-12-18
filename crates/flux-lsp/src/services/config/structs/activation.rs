/// When a server is wanted in a project (plugin API 0.4 `activation`): one of `files` is in the
/// project's root or in the folder of the nearest `package.json` above the file, or one of
/// `dependencies` is among that `package.json`'s `dependencies`, `devDependencies` or
/// `peerDependencies`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Activation {
    /// Patterns of file names ([`flux_platform::glob`]): `eslint.config.*`, `.eslintrc*`.
    pub files: Vec<String>,
    /// npm package names; a pattern matches within a part: `@tailwindcss/*`.
    pub dependencies: Vec<String>,
}
