//! `cargo run` and `cargo test`: cargo builds and names its programs, Flux starts one the way cargo
//! would.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use flux_run::TestId;
use serde_json::{Value, json};

use crate::api::{DebugError, OutputKind};
use crate::model::launching::{Artifact, CargoCommand, chosen_artifact};
use crate::services::preparing::{Built, Task, environment};

/// Where a system looks for the libraries of a program.
const LIBRARIES: &str = if cfg!(target_os = "macos") {
    "DYLD_FALLBACK_LIBRARY_PATH"
} else if cfg!(windows) {
    "PATH"
} else {
    "LD_LIBRARY_PATH"
};

const NOT_TOLD: &str = "Cargo hasn't told the variables of the program: those of [env] and of \
                        build.rs may be missing";

pub(in crate::services::preparing) fn built(task: &Task) -> Result<Built, DebugError> {
    let cargo = task.needs(&task.spec.program)?;
    let command = CargoCommand::of(&task.spec.args).ok_or(DebugError::NoAdapter)?;
    task.pre_launch()?;
    let mut artifacts = Vec::new();
    let mut folders = Vec::new();
    let colors = [("CARGO_TERM_COLOR", "always")];
    let build = (task.spec.program.as_str(), command.build.as_slice());
    task.build(build, &task.spec.cwd, &colors, |kind, line| {
        let message = match kind == OutputKind::Stdout && line.starts_with('{') {
            true => serde_json::from_str::<Value>(line).ok(),
            false => None,
        };
        let Some(message) = message else {
            return false;
        };
        artifacts.extend(Artifact::of(&message));
        folders.extend(linked(&message));
        true
    })?;
    // The tests of a package are given its programs, too.
    artifacts.retain(|artifact| artifact.test == command.tests);
    let artifact = meant(task, &command, &artifacts)?;
    let manifest = manifest(artifact);
    let args = match command.tests && has_harness(artifact, &manifest) {
        true => command.test_args(),
        false => command.args.clone(),
    };
    Ok(Built {
        program: artifact.program.clone(),
        args,
        cwd: match command.tests {
            true => artifact.package().to_path_buf(),
            false => task.spec.cwd.clone(),
        },
        env: variables(task, &command, artifact, &manifest, (&cargo, folders))?,
        lines: artifact.debuggable,
    })
}

/// The program to debug: the one cargo itself would run, the one with the chosen tests, or the one
/// with a breakpoint.
fn meant<'a>(
    task: &Task,
    command: &CargoCommand,
    artifacts: &'a [Artifact],
) -> Result<&'a Artifact, DebugError> {
    if artifacts.is_empty() {
        return Err(DebugError::NothingBuilt);
    }
    if !command.tests {
        let by_default = artifacts.iter().find(|artifact| {
            let manifest = manifest(artifact);
            let name = manifest.get("package").and_then(|it| it.get("default-run"));
            name.and_then(toml::Value::as_str) == Some(&artifact.name)
        });
        if let Some(artifact) = by_default {
            return Ok(artifact);
        }
    }
    let has_chosen = |artifact: &&Artifact| {
        let source = |test: &TestId| artifact.source == task.root.join(&test.scope);
        task.request.tests.iter().any(source)
    };
    let chosen: Vec<Artifact> = artifacts.iter().filter(has_chosen).cloned().collect();
    let title = match chosen.is_empty() {
        true => chosen_artifact(artifacts, &task.marked_files()),
        false => chosen_artifact(&chosen, &task.marked_files()),
    }
    .map_err(DebugError::Several)?;
    let program = &title.program;
    let same = artifacts
        .iter()
        .find(|artifact| artifact.program == *program);
    same.ok_or(DebugError::NothingBuilt)
}

/// The folders a build script links from: `native=/p/target/debug/build/x/out`.
fn linked(message: &Value) -> Vec<PathBuf> {
    if message["reason"] != "build-script-executed" {
        return Vec::new();
    }
    let paths = message["linked_paths"].as_array().into_iter().flatten();
    paths
        .filter_map(Value::as_str)
        .map(|path| match path.split_once('=') {
            Some(("native" | "dependency" | "all" | "crate", path)) => path,
            _ => path,
        })
        .map(PathBuf::from)
        .collect()
}

fn manifest(artifact: &Artifact) -> toml::Table {
    let text = fs::read_to_string(&artifact.manifest).unwrap_or_default();
    text.parse().unwrap_or_default()
}

/// Whether the target has the test harness of Rust, which knows `--nocapture`.
fn has_harness(artifact: &Artifact, manifest: &toml::Table) -> bool {
    let kind = manifest.get(&artifact.kind);
    let targets = match kind {
        Some(toml::Value::Array(targets)) => targets.as_slice(),
        Some(one) => std::slice::from_ref(one),
        None => &[],
    };
    !targets.iter().any(|target| {
        let name = target.get("name").and_then(toml::Value::as_str);
        name.is_none_or(|name| name == artifact.name)
            && target.get("harness").and_then(toml::Value::as_bool) == Some(false)
    })
}

/// What cargo gives the programs it starts, as it says itself; what is known without it, if it
/// doesn't.
fn variables(
    task: &Task,
    command: &CargoCommand,
    artifact: &Artifact,
    manifest: &toml::Table,
    (cargo, folders): (&Path, Vec<PathBuf>),
) -> Result<Vec<(String, String)>, DebugError> {
    // Next to the program, or a folder up for a test: `target/debug/deps`.
    let own = artifact.program.parent().unwrap_or(Path::new(""));
    let out = match own
        .file_name()
        .is_some_and(|name| name == "deps" || name == "examples")
    {
        true => own.parent().unwrap_or(own),
        false => own,
    };
    let compiler = compiler_libraries(task, command)?;
    // The system the program is for: of `lib/rustlib/<system>/lib`, or of `target/<system>/debug`.
    let named = compiler.as_deref().into_iter().chain([out]);
    let names = named.filter_map(|folder| folder.parent()?.file_name()?.to_str());
    let mut systems: Vec<String> = names.map(String::from).collect();
    // The compiler of `PATH` may be another than cargo's.
    let host = host(task, command)?.filter(|host| !systems.contains(host));
    systems.extend(host);
    // Whatever it is for, the program itself must not run.
    systems.push("cfg(all())".to_string());
    let mut variables = match asked(task, command, artifact, &systems)? {
        Some(given) => news(given, &task.shell),
        None => {
            task.warn(NOT_TOLD);
            known(artifact, manifest, cargo)
        }
    };
    // The shell of macOS keeps this one from what it starts.
    let is_libraries = |key: &str| match cfg!(windows) {
        true => key.eq_ignore_ascii_case(LIBRARIES),
        false => key == LIBRARIES,
    };
    if !variables.iter().any(|(key, _)| is_libraries(key)) {
        variables.extend(libraries(task, folders, out, compiler));
    }
    Ok(variables)
}

/// Cargo starts something else in the place of the program: all that it gives is told.
fn asked(
    task: &Task,
    command: &CargoCommand,
    artifact: &Artifact,
    systems: &[String],
) -> Result<Option<Vec<(String, String)>>, DebugError> {
    // The line of `cmd` would be cut there.
    let program = artifact.program.to_string_lossy();
    if cfg!(windows) && program.contains(['&', '|', '<', '>', '^', '%']) {
        return Ok(None);
    }
    let words = environment::runner();
    // Cargo refuses a list where the project has a line, and starts nothing then.
    for runner in [json!(words), json!(words.join(" "))] {
        let args = command.asking(artifact, &runner, systems);
        let said = task.ask_raw(&task.spec.program, &args, &task.spec.cwd)?;
        let given =
            said.and_then(|said| environment::given(&environment::text(&said), &artifact.program));
        if given.as_ref().is_some_and(|given| !given.is_empty()) {
            return Ok(given);
        }
    }
    Ok(None)
}

/// The system of cargo itself.
fn host(task: &Task, command: &CargoCommand) -> Result<Option<String>, DebugError> {
    let mut args: Vec<String> = command.toolchain.iter().cloned().collect();
    args.push("-vV".to_string());
    let said = task
        .ask(&task.spec.program, &args, &task.spec.cwd)?
        .unwrap_or_default();
    let host = said.lines().find_map(|line| line.strip_prefix("host: "));
    Ok(host.map(String::from))
}

/// Without what the program has from the user's shell anyway, and what every shell has its own.
fn news(given: Vec<(String, String)>, shell: &BTreeMap<String, String>) -> Vec<(String, String)> {
    const OWN: &[&str] = &["_", "SHLVL", "PWD", "OLDPWD", "PROMPT"];
    let is_new = |(key, value): &(String, String)| {
        !OWN.contains(&key.as_str()) && shell.get(key) != Some(value)
    };
    given.into_iter().filter(is_new).collect()
}

fn known(artifact: &Artifact, manifest: &toml::Table, cargo: &Path) -> Vec<(String, String)> {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let mut variables = vec![
        ("CARGO".to_string(), text(cargo)),
        ("CARGO_MANIFEST_DIR".to_string(), text(artifact.package())),
        ("CARGO_MANIFEST_PATH".to_string(), text(&artifact.manifest)),
    ];
    let package = |key: &str| manifest.get("package").and_then(|it| it.get(key)?.as_str());
    for (name, key) in [("CARGO_PKG_NAME", "name"), ("CARGO_PKG_VERSION", "version")] {
        variables.extend(package(key).map(|value| (name.to_string(), value.to_string())));
    }
    variables
}

/// Where the compiler keeps the libraries of its programs.
fn compiler_libraries(task: &Task, command: &CargoCommand) -> Result<Option<PathBuf>, DebugError> {
    if task.find("rustc").is_none() {
        return Ok(None);
    }
    let mut asked: Vec<String> = command.toolchain.iter().cloned().collect();
    asked.extend(["--print".to_string(), "target-libdir".to_string()]);
    let said = task.ask("rustc", &asked, &task.spec.cwd)?;
    let line = said.and_then(|said| Some(said.lines().last()?.trim().to_string()));
    Ok(line.filter(|line| !line.is_empty()).map(PathBuf::from))
}

/// The variable with the folders of the libraries, as cargo makes it.
fn libraries(
    task: &Task,
    mut folders: Vec<PathBuf>,
    out: &Path,
    compiler: Option<PathBuf>,
) -> Option<(String, String)> {
    // What isn't the project's is found by the system.
    folders.retain(|folder| folder.starts_with(out));
    folders.extend([out.join("deps"), out.to_path_buf()]);
    folders.extend(compiler);
    let mut had = task.shell.get(LIBRARIES).cloned().unwrap_or_default();
    if had.is_empty() && cfg!(target_os = "macos") {
        // As the system does without the variable.
        let home = task.shell.get("HOME").cloned().unwrap_or_default();
        had = format!("{home}/lib:/usr/local/lib:/usr/lib");
    }
    folders.extend(std::env::split_paths(&had));
    let joined = std::env::join_paths(&folders).ok()?;
    Some((LIBRARIES.to_string(), joined.to_string_lossy().into_owned()))
}

#[cfg(test)]
mod tests {
    use flux_run::RunConfig;

    use super::*;
    use crate::DebugSession;
    use crate::api::DebugRequest;
    use crate::model::adapters::AdapterRegistry;

    #[test]
    fn a_target_may_have_its_own_harness() {
        let artifact = |name: &str, kind: &str| Artifact {
            name: name.into(),
            kind: kind.into(),
            source: PathBuf::new(),
            manifest: PathBuf::new(),
            program: PathBuf::new(),
            test: true,
            debuggable: true,
        };
        let manifest: toml::Table =
            "[lib]\nharness = false\n[[test]]\nname = 'ui'\nharness = false\n\
                                     [[test]]\nname = 'cli'\n"
                .parse()
                .unwrap();
        for (name, kind, harness) in [
            ("ui", "test", false),
            ("cli", "test", true),
            ("found", "test", true),
            ("orbit", "lib", false),
            ("orbit", "bin", true),
        ] {
            assert_eq!(
                has_harness(&artifact(name, kind), &manifest),
                harness,
                "{name}"
            );
        }
    }

    /// A project with variables of every kind; whatever of it runs leaves a trace.
    fn envy(name: &str) -> PathBuf {
        let name = format!("flux dap {name} {}", std::process::id());
        let root = std::env::temp_dir().join(name);
        for (file, text) in [
            (
                "Cargo.toml",
                "[package]\nname = 'envy'\nversion.workspace = true\nedition = '2021'\n\
                 [[bin]]\nname = 'envy'\npath = 'src/main.rs'\ntest = false\n\
                 [workspace]\n[workspace.package]\nversion = '3.2.1'\n",
            ),
            (
                ".cargo/config.toml",
                "[env]\nFROM_CONFIG = 'a да b'\nOWN = 'config'\n\
                 FORCED = { value = 'config', force = true }\n[build]\ntarget-dir = 'out dir'\n",
            ),
            (
                "build.rs",
                "fn main() { println!(\"cargo:rustc-env=FROM_BUILD=yes\"); }",
            ),
            (
                "src/main.rs",
                "fn main() { std::fs::write(\"ran\", \"\").unwrap(); }",
            ),
            // The examples of the guide as well.
            (
                "src/lib.rs",
                "//! ```\n//! std::fs::write(\"ran\", \"\").unwrap();\n//! ```\n",
            ),
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        root
    }

    /// The variables the program of `command` gets when the configuration has two of its own and
    /// `more`.
    fn variables_in(root: &Path, command: &str, more: &[(&str, &Path)]) -> Value {
        let mut config = RunConfig::new_project("proj-1", "App");
        config.command = command.into();
        for (key, value) in [("OWN", "mine".as_ref()), ("FORCED", "mine".as_ref())]
            .iter()
            .chain(more)
        {
            let value = value.to_string_lossy().into_owned();
            config.env.push((key.to_string(), value));
        }
        let request = DebugRequest {
            root: root.to_path_buf(),
            config,
            tests: Vec::new(),
        };
        let (tell, told) = std::sync::mpsc::channel();
        let _session = DebugSession::start(
            move |preparing| {
                let adapters = AdapterRegistry::default();
                let adapter = adapters.get("codelldb").unwrap();
                let task = Task::new(preparing, adapter, &request, &[])?;
                let _ = tell.send(built(&task).map(|built| task.env(&built.env)));
                Err(DebugError::Canceled)
            },
            Vec::new(),
        );
        told.recv()
            .unwrap()
            .unwrap_or_else(|error| panic!("{command}: {error:?}"))
    }

    /// Cargo has told them all, and nothing of the project ran for that.
    fn assert_told(root: &Path, command: &str, more: &[(&str, &Path)]) {
        let variables = variables_in(root, command, more);
        let given = |name: &str| variables[name].as_str();
        assert_eq!(
            given("FROM_CONFIG"),
            Some("a да b"),
            "{command}: {variables}"
        );
        assert_eq!(given("FROM_BUILD"), Some("yes"), "{command}");
        assert_eq!(given("CARGO_PKG_VERSION"), Some("3.2.1"), "{command}");
        assert_eq!(given("OWN"), Some("mine"), "{command}");
        assert_eq!(given("FORCED"), Some("config"), "{command}");
        assert!(!root.join("ran").exists(), "{command}");
    }

    #[test]
    fn a_program_is_given_what_cargo_gives_it() {
        let root = envy("cargo");
        for command in ["cargo run -- one", "cargo test"] {
            assert_told(&root, command, &[]);
        }
        fs::remove_dir_all(&root).ok();
    }

    /// The project has a runner of its own for this system: in a line, not as a list.
    fn add_runner(root: &Path) {
        let mut cargo = std::process::Command::new(env!("CARGO"));
        let said = cargo.arg("-vV").output().unwrap().stdout;
        let said = String::from_utf8(said).unwrap();
        let system = said.lines().find_map(|it| it.strip_prefix("host: "));
        let settings = root.join(".cargo/config.toml");
        let mut text = fs::read_to_string(&settings).unwrap();
        text += &format!("[target.{}]\nrunner = 'none -x'\n", system.unwrap());
        fs::write(&settings, text).unwrap();
    }

    #[test]
    fn a_runner_of_the_project_is_not_in_the_way() {
        let root = envy("runner");
        add_runner(&root);
        assert_told(&root, "cargo run", &[]);
        fs::remove_dir_all(&root).ok();
    }

    /// `cargo run` where `PATH` has cargo alone, its compiler is named aside, and no profile of the
    /// user's brings that back.
    #[cfg(unix)]
    fn assert_told_without_compiler(root: &Path) {
        let cargo = Path::new(env!("CARGO"));
        let tools = root.join("tools");
        fs::create_dir_all(&tools).unwrap();
        std::os::unix::fs::symlink(cargo, tools.join("cargo")).ok();
        let compiler = cargo.with_file_name("rustc");
        let more = [
            ("PATH", tools.as_path()),
            ("ZDOTDIR", &tools),
            ("RUSTC", &compiler),
        ];
        assert_told(root, "cargo run", &more);
    }

    #[test]
    #[cfg(unix)]
    fn without_a_compiler_in_the_path_the_program_doesnt_run() {
        let root = envy("rustc");
        assert_told_without_compiler(&root);
        add_runner(&root);
        assert_told_without_compiler(&root);
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    #[cfg(unix)]
    fn with_a_compiler_for_another_system_the_program_doesnt_run() {
        use std::os::unix::fs::PermissionsExt;

        let root = envy("other rustc");
        let other = root.join("tools/rustc");
        fs::create_dir_all(other.parent().unwrap()).unwrap();
        fs::write(&other, "#!/bin/sh\necho /x/lib/rustlib/other-system/lib\n").unwrap();
        fs::set_permissions(&other, fs::Permissions::from_mode(0o755)).unwrap();
        assert_told_without_compiler(&root);
        add_runner(&root);
        assert_told_without_compiler(&root);
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn only_what_cargo_adds_is_passed_on() {
        let pairs = |all: &[(&str, &str)]| -> Vec<(String, String)> {
            let pairs = all.iter();
            pairs
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect()
        };
        let given = pairs(&[
            ("HOME", "/h"),
            ("PATH", "/c:/bin"),
            ("PWD", "/p"),
            ("FROM_CONFIG", "yes"),
        ]);
        let shell = pairs(&[("HOME", "/h"), ("PATH", "/bin")])
            .into_iter()
            .collect();
        let new = pairs(&[("PATH", "/c:/bin"), ("FROM_CONFIG", "yes")]);
        assert_eq!(news(given, &shell), new);
    }

    #[test]
    fn build_scripts_name_their_folders() {
        let message = json!({
            "reason": "build-script-executed",
            "linked_paths": ["native=/t/debug/build/a/out", "/opt/lib"],
        });
        let folders = ["/t/debug/build/a/out", "/opt/lib"].map(PathBuf::from);
        assert_eq!(linked(&message), folders);
        assert!(linked(&json!({ "reason": "build-finished" })).is_empty());
    }
}
