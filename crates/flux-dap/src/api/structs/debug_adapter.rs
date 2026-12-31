use std::collections::BTreeMap;

use flux_lsp::Install;
use serde_json::Value;

use super::super::enums::adapter_origin::AdapterOrigin;
use super::super::enums::start_kind::StartKind;

/// How the programs of some languages are debugged: the adapter — a program that speaks the Debug
/// Adapter Protocol — and what it is told.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugAdapter {
    /// `debugpy`. A plugin's or a project's adapter with the id of another takes its place.
    pub id: String,
    /// What people call it: `Python · debugpy`.
    pub name: String,
    /// The languages of run configurations it debugs: `python`.
    pub languages: Vec<String>,
    /// The programs whose commands it debugs, without `.exe`: `php`, `ruby`.
    pub programs: Vec<String>,
    /// The files breakpoints are set in, by their extensions without the dot.
    pub extensions: Vec<String>,
    /// The adapter's program: a name looked for in `PATH`, or a path. `{adapter-dir}` here and in
    /// `args` is the folder Flux installed the adapter in.
    pub command: String,
    /// `{port}` in one of them is a free port the adapter listens on; without it Flux talks to the
    /// adapter through its stdin and stdout.
    pub args: Vec<String>,
    /// More variables for the adapter's process.
    pub env: BTreeMap<String, String>,
    /// How Flux installs it when it isn't on the machine; none — it can't.
    pub install: Option<Install>,
    pub start: StartKind,
    /// What `start` is asked with. A string that is one of these alone becomes what it stands for
    /// (`"{args}"` — a list), inside another string only the text ones are filled in:
    /// - `{program}` — the file to debug: the first argument of the command that is a file, else the
    ///   program of the command; `{args}` — the arguments after it;
    /// - `{command}`, `{command-args}` — the command as it is written;
    /// - `{cwd}`, `{env}` — its folder and its variables; `{root}` — the project.
    pub arguments: Value,
    pub origin: AdapterOrigin,
}
