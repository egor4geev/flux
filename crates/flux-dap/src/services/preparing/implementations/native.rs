//! Rust, C and C++: the program cargo has built, or a file that is there already.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::api::DebugError;
use crate::model::launching::{is_python, program_name};
use crate::services::preparing::{Binary, Built, Task, Told, binary, cargo};

const NO_LINES: &str = "The program has no debug information: breakpoints won't stop in it. Build it \
                        with -g, and don't strip it";
const NO_CARGO_LINES: &str = "The program has no debug information: breakpoints won't stop in it. Add \
                              debug = true to its profile in Cargo.toml";

pub(in crate::services::preparing) fn told(task: &Task) -> Result<Told, DebugError> {
    let (built, languages, no_lines) = match program_name(&task.spec.program) {
        _ if task.attaches() => {
            let mut arguments = json!({});
            if let Some(program) = task.find(&task.spec.program) {
                rename_files(task, &program, &mut arguments);
            }
            return adapter(task, arguments, task.spec.cwd.clone());
        }
        "cargo" => (cargo::built(task)?, json!(["rust"]), NO_CARGO_LINES),
        _ => (file(task)?, json!(["cpp"]), NO_LINES),
    };
    if !built.lines {
        task.warn(no_lines);
    }
    let mut arguments = json!({
        "program": built.program,
        "args": built.args,
        "cwd": built.cwd,
        "env": task.env(&built.env),
        "sourceLanguages": languages,
    });
    rename_files(task, &built.program, &mut arguments);
    adapter(task, arguments, built.cwd)
}

fn adapter(task: &Task, arguments: Value, cwd: PathBuf) -> Result<Told, DebugError> {
    let recipe = task.adapter.install.as_ref().ok_or(DebugError::NoAdapter)?;
    let entry = task.install(recipe, None)?;
    let filling = task.filling(Some(&entry))?;
    Ok(Told {
        program: entry.to_string_lossy().into_owned(),
        args: task.args(&filling),
        cwd,
        arguments,
        page: None,
        // There LLDB gives the program the adapter's own output; elsewhere the adapter passes it on.
        shares_output: cfg!(windows) && !task.attaches(),
        filling,
    })
}

fn file(task: &Task) -> Result<Built, DebugError> {
    let program = ready(task)?;
    let lines = !matches!(binary::of(&program), Some(Binary::Native { lines: false }));
    Ok(Built {
        program,
        args: task.spec.args.clone(),
        cwd: task.spec.cwd.clone(),
        env: Vec::new(),
        lines,
    })
}

/// A build before this one may have called the folder of the project as the user does.
fn rename_files(task: &Task, program: &Path, arguments: &mut Value) {
    if is_from_written(task, program) {
        let written = task.request.root.to_string_lossy();
        arguments["sourceMap"] = json!({ written: task.root });
    }
}

/// The files in the program are called as the project was opened, not by their real paths.
pub(in crate::services::preparing) fn is_from_written(task: &Task, program: &Path) -> bool {
    task.root != task.request.root
        && binary::is_from(program, &task.request.root)
        && !binary::is_from(program, &task.root)
}

/// The file of the command, after what builds it.
pub(in crate::services::preparing) fn ready(task: &Task) -> Result<PathBuf, DebugError> {
    task.pre_launch()?;
    let found = task.needs(&task.spec.program)?;
    Ok(flux_platform::path_style::canonicalize(&found).unwrap_or(found))
}

/// The adapter for a program that is only a file: its name says nothing, what is in it does. None —
/// nothing debugs it.
pub(in crate::services::preparing) fn own_adapter(program: &Path) -> Option<&'static str> {
    Some(match binary::of(program) {
        Some(Binary::Go) => "delve",
        Some(Binary::Script(name)) => match name.as_str() {
            "node" | "tsx" | "ts-node" => "js-debug",
            name if is_python(name) => "debugpy",
            _ => return None,
        },
        Some(Binary::Native { .. }) | None => "codelldb",
    })
}
