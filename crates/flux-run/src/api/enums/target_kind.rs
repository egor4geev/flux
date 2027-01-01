/// What a mark in the code runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetKind {
    /// A program: `main`.
    Main,
    Test,
    /// A group of tests: a module, a `describe`, a class.
    Suite,
    /// A command of a manifest: a script of `package.json`, a target of a `Makefile`.
    Script,
}
