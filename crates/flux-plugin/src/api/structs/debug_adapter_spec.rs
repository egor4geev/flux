//! A debug adapter.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::api::InstallSpec;

/// A program that speaks the Debug Adapter Protocol (API 0.13): what it debugs, how it is started,
/// what it is told, and how Flux installs it when it isn't on the machine.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugAdapterSpec {
    /// Its key: a later plugin's adapter with the same id takes its place, a project changes it in
    /// `.flux/debug.toml` by it, and it is the adapter's folder among installed programs.
    pub id: String,
    /// What people call it; its id, when it doesn't say.
    pub name: String,
    /// The programs whose commands it debugs: "php" — `php artisan serve`.
    pub programs: Vec<String>,
    /// The languages of the run configurations it debugs; their files have breakpoints.
    pub languages: Vec<String>,
    /// Instead of the languages' files: the extensions of those with breakpoints.
    pub extensions: Vec<String>,
    /// The adapter's program; `{adapter-dir}` here and in `args` is what `install` has put there.
    pub command: String,
    /// With `{port}` in one of them the adapter listens on that port, otherwise it talks through its
    /// input and output.
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    /// It joins a program that runs already, instead of starting one.
    pub attach: bool,
    /// What it is told in its `launch` or `attach` request.
    pub arguments: Option<Value>,
    pub install: Option<InstallSpec>,
}
