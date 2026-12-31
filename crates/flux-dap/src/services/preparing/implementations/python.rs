//! Python: the program of the command, or the script that starts one (`pytest`, `uvicorn`), in the
//! interpreter the command would take.

use std::path::{Path, PathBuf};

use flux_lsp::install::PythonVersion;
use flux_platform::process::find_in_path;
use serde_json::{Value, json};

use crate::api::{DebugError, OutputKind};
use crate::model::launching::{
    command_inside, is_python, program_name, python_target, script_interpreter,
};
use crate::services::preparing::{Python, Task, Told, binary};

const OLDEST: PythonVersion = [3, 8, 0];
const TOO_OLD: &str = "The debugger needs Python 3.8 or newer";

/// The interpreter tells about itself between two marks: profiles and tools print their own things.
/// `os` is loaded in every Python before a line of the user's is; a module of the project can't take
/// its place.
const QUESTION: &str = "import sys, os; w = getattr(sys.stdout, 'buffer', sys.stdout); \
    e = getattr(os, 'environb', None); \
    e = [k + b'=' + v for k, v in e.items()] if e else \
        [(k + '=' + v).encode('utf-8', 'replace') for k, v in os.environ.items()]; \
    c = lambda s: s if isinstance(s, bytes) else s.encode('utf-8', 'replace'); \
    w.write(b'\\0'.join([b'flux-begin', c(sys.executable), \
        c('.'.join(map(str, sys.version_info[:3]))), c(os.getcwd())] + e + [b'flux-end']) + b'\\n')";
const BEGIN: &str = "flux-begin\0";
const END: &str = "\0flux-end";

/// Tools that run a program in the environment of the project.
const MANAGERS: &[&str] = &["uv", "poetry", "pipenv", "pdm"];

/// Variables every process has its own.
const OWN: &[&str] = &["_", "SHLVL", "PWD", "OLDPWD"];

pub(in crate::services::preparing) fn told(task: &Task) -> Result<Told, DebugError> {
    let (python, arguments) = match task.attaches() {
        true => (usual(task)?, json!({})),
        false => {
            let (python, mut arguments) = taken(task)?;
            arguments["python"] = json!([python.program]);
            arguments["cwd"] = json!(python.cwd);
            arguments["env"] = task.env(&python.env);
            (python, arguments)
        }
    };
    let recipe = task.adapter.install.as_ref().ok_or(DebugError::NoAdapter)?;
    let entry = task.install(recipe, Some(python.version))?;
    let filling = task.filling(Some(&entry))?;
    if !task.attaches() {
        task.pre_launch()?;
    }
    Ok(Told {
        program: python.program.to_string_lossy().into_owned(),
        args: task.args(&filling),
        cwd: python.cwd,
        arguments,
        page: None,
        shares_output: false,
        filling,
    })
}

/// The version of the Python `command` starts, for a package it is going to run.
pub(in crate::services::preparing) fn version(
    task: &Task,
    command: &str,
) -> Result<PythonVersion, DebugError> {
    match is_python(program_name(command)) && task.find(command).is_some() {
        true => asked(task, command, &[], false),
        false => usual(task),
    }
    .map(|python| python.version)
}

// --- The command taken apart ---

/// The interpreter, and what it is asked to run.
fn taken(task: &Task) -> Result<(Python, Value), DebugError> {
    let (program, args) = (&task.spec.program, &task.spec.args);
    let name = program_name(program);
    if MANAGERS.contains(&name) {
        task.needs(program)?;
        let (at, module) = command_inside(args).ok_or(DebugError::NoAdapter)?;
        let python = asked(task, program, &args[..at - usize::from(module)], true)?;
        let run = match module {
            true => run_module(&[], &args[at], &args[at + 1..]),
            false => inside(task, &python, &args[at..])?,
        };
        return Ok((python, run));
    }
    let found = task.needs(program)?;
    if is_python(name) {
        // `py -3.12 app.py`: which one is meant.
        let which = |arg: &&String| arg.starts_with("-3") || arg.starts_with("-V:");
        let own = args
            .iter()
            .take_while(|arg| name == "py" && which(arg))
            .count();
        let python = asked(task, program, &args[..own], false)?;
        return Ok((python, interpreted(&args[own..], &task.spec.cwd)?));
    }
    let interpreter = interpreter_of(task, &found)?;
    if !is_source(program) && interpreter.is_none() {
        let python = match beside(&found) {
            Some(python) => asked(task, &python.to_string_lossy(), &[], false)?,
            None => usual(task)?,
        };
        return Ok((python, run_module(&[], module_of(name), args)));
    }
    let python = match interpreter {
        Some(interpreter) => asked(task, &interpreter, &[], false)?,
        None => usual(task)?,
    };
    Ok((python, wrapped(&found, args)))
}

/// What `uv run` and the like start in the environment of `python`.
fn inside(task: &Task, python: &Python, words: &[String]) -> Result<Value, DebugError> {
    let (word, args) = words.split_first().ok_or(DebugError::NoAdapter)?;
    let name = program_name(word);
    if is_python(name) {
        return interpreted(args, &python.cwd);
    }
    if is_source(word) || word.contains(['/', '\\']) {
        return Ok(wrapped(&python.cwd.join(word), args));
    }
    let path = python
        .env
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("path"));
    let found = path.and_then(|(_, path)| find_in_path(word, path.as_ref()));
    let found = (found.or_else(|| task.find(word)))
        .ok_or_else(|| DebugError::MissingProgram(word.clone()))?;
    Ok(match interpreter_of(task, &found)? {
        Some(_) => wrapped(&found, args),
        None => run_module(&[], module_of(name), args),
    })
}

/// The arguments of the interpreter: its keys, the program or the module, the rest is theirs.
fn interpreted(args: &[String], cwd: &Path) -> Result<Value, DebugError> {
    let (at, module) = python_target(args).ok_or(DebugError::NoAdapter)?;
    let keys = &args[..at - usize::from(module)];
    Ok(match module {
        true => run_module(keys, &args[at], &args[at + 1..]),
        false => {
            let mut run = wrapped(&cwd.join(&args[at]), &args[at + 1..]);
            run["pythonArgs"] = json!(keys);
            run
        }
    })
}

fn wrapped(program: &Path, args: &[String]) -> Value {
    json!({ "program": program, "args": args })
}

fn run_module(keys: &[String], module: &str, args: &[String]) -> Value {
    json!({ "module": module, "args": args, "pythonArgs": keys })
}

/// The module behind a script an installer has made.
fn module_of(name: &str) -> &str {
    match name {
        "django-admin" => "django",
        "py.test" => "pytest",
        name => name,
    }
}

fn is_source(program: &str) -> bool {
    program.ends_with(".py") || program.ends_with(".pyw")
}

/// The interpreter of a script, by its first line. None for what isn't Python's own text: a `.exe`
/// of Windows, or a stand-in that looks for the real one.
fn interpreter_of(task: &Task, script: &Path) -> Result<Option<String>, DebugError> {
    let head = binary::head(script);
    if let Some(python) = script_interpreter(&String::from_utf8_lossy(&head)) {
        return match task.find(&python) {
            Some(_) => Ok(Some(python)),
            // The environment was moved or its Python has been removed.
            None => Err(DebugError::MissingProgram(python)),
        };
    }
    Ok(None)
}

/// The interpreter of a `Scripts\pytest.exe`: next to it in an environment of a project, a folder up
/// in an installed Python.
fn beside(script: &Path) -> Option<PathBuf> {
    let folder = script.parent()?;
    let mut places = [Some(folder), folder.parent()].into_iter().flatten();
    places.find_map(|place| {
        let python = place.join("python.exe");
        python.is_file().then_some(python)
    })
}

// --- The interpreter ---

/// The one that is meant when none is named.
fn usual(task: &Task) -> Result<Python, DebugError> {
    let names = ["python3", "python"];
    let found = names.into_iter().find(|name| task.find(name).is_some());
    asked(task, found.unwrap_or("python3"), &[], false)
}

/// Asks the Python that `program args` starts about itself. `manager` — it is started by a tool that
/// may have an environment to put in order first, and gives it variables of its own.
fn asked(task: &Task, program: &str, args: &[String], manager: bool) -> Result<Python, DebugError> {
    task.needs(program)?;
    let mut args = args.to_vec();
    args.extend(manager.then(|| "python".to_string()));
    args.extend(["-c".to_string(), QUESTION.to_string()]);
    let mut said = String::new();
    let mut hear = |kind: OutputKind, line: &str| {
        if kind == OutputKind::Stdout {
            said.push_str(line);
            said.push('\n');
        }
        kind == OutputKind::Stdout
    };
    let cwd = &task.spec.cwd;
    match manager {
        true => task.build((program, &args), cwd, &[], hear)?,
        false => {
            task.run(program, &args, cwd, |kind, line| {
                hear(kind, line);
            })?;
        }
    }
    let python = answer(&said).ok_or_else(|| DebugError::MissingProgram(program.to_string()))?;
    if python.version < OLDEST {
        return task.installed(Err(TOO_OLD.to_string()));
    }
    let differs = |(key, value): &(String, String)| {
        manager && !OWN.contains(&key.as_str()) && task.shell.get(key) != Some(value)
    };
    Ok(Python {
        env: python.env.into_iter().filter(differs).collect(),
        ..python
    })
}

fn answer(said: &str) -> Option<Python> {
    let start = said.find(BEGIN)? + BEGIN.len();
    let text = &said[start..];
    let mut fields = text[..text.find(END)?].split('\0');
    let program = fields.next().filter(|program| !program.is_empty())?;
    let version: Vec<u32> = fields.next()?.split('.').flat_map(str::parse).collect();
    let cwd = fields.next()?;
    let pairs = fields.filter_map(|pair| pair.split_once('='));
    Some(Python {
        program: PathBuf::from(program),
        version: version.try_into().ok()?,
        cwd: PathBuf::from(cwd),
        env: pairs
            .map(|(key, value)| (key.into(), value.into()))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn the_answer_is_read_among_what_a_profile_prints() {
        let said = "Welcome=1\nflux-begin\0/v/bin/python\x003.12.4\0/p/app\0A=1\0B=x\ny=2\0flux-end\nBye\n";
        let python = answer(said).unwrap();
        assert_eq!(python.program, Path::new("/v/bin/python"));
        assert_eq!(python.version, [3, 12, 4]);
        assert_eq!(python.cwd, Path::new("/p/app"));
        let env = [("A", "1"), ("B", "x\ny=2")];
        assert_eq!(
            python.env,
            env.map(|(key, value)| (key.into(), value.into()))
        );
        assert!(answer("flux-begin\0/v/bin/python").is_none());
        assert!(answer("").is_none());
    }

    #[test]
    fn a_program_of_windows_has_its_python_beside() {
        let name = format!("flux-dap-beside-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let scripts = root.join("Scripts");
        fs::create_dir_all(&scripts).unwrap();
        let pytest = scripts.join("pytest.exe");
        assert_eq!(beside(&pytest), None);
        fs::write(root.join("python.exe"), "").unwrap();
        assert_eq!(beside(&pytest), Some(root.join("python.exe")));
        fs::write(scripts.join("python.exe"), "").unwrap();
        assert_eq!(beside(&pytest), Some(scripts.join("python.exe")));
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_interpreter_is_asked_for_a_file_or_a_module() {
        let cwd = Path::new("/p");
        let run = |text: &str| interpreted(&words(text), cwd);
        assert_eq!(
            run("-u -X dev app.py -p 80").unwrap(),
            json!({ "program": cwd.join("app.py"), "args": ["-p", "80"], "pythonArgs": ["-u", "-X", "dev"] })
        );
        assert_eq!(
            run("-B -m pytest -x").unwrap(),
            json!({ "module": "pytest", "args": ["-x"], "pythonArgs": ["-B"] })
        );
        assert!(run("-c pass").is_err());
        assert_eq!(module_of("django-admin"), "django");
        assert_eq!(module_of("uvicorn"), "uvicorn");
    }
}
