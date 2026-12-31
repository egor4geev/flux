use std::path::{Path, PathBuf};
use std::process::Command;

use flux_lsp::Install;
use flux_lsp::config::deep_merge;
use flux_lsp::install::{self, Progress, PythonVersion};
use flux_platform::path_style::canonicalize;
use flux_platform::process::find_in_path;
use flux_run::{RunDebug, TestCommand, login_shell_command, resolve_spec, test_command};
use serde_json::{Map, Value, json};

use crate::api::{
    AdapterOrigin, Breakpoint, DebugAdapter, DebugError, DebugLaunch, DebugRequest, OutputKind,
    StartKind, StartStep, Transport,
};
use crate::model::adapters::AdapterRegistry;
use crate::model::launching::{Filling, program_name};
use crate::services::preparing::{Task, Told, environment, free_port};
use crate::services::session::Preparing;

impl<'a> Task<'a> {
    pub(in crate::services::preparing) fn new(
        preparing: &'a Preparing,
        adapter: &'a DebugAdapter,
        request: &'a DebugRequest,
        breakpoints: &'a [Breakpoint],
    ) -> Result<Self, DebugError> {
        let (config, root) = (&request.config, &request.root);
        let tests = match attaches(request) {
            true => None,
            false => test_command(config, root, &request.tests).map_err(DebugError::Run)?,
        };
        let (mut spec, tests) = match tests {
            Some(TestCommand { runner, spec, keys }) => (spec, Some((runner, keys))),
            None => (resolve_spec(config, root).map_err(DebugError::Run)?, None),
        };
        let real = |path: &Path| canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        spec.cwd = real(&spec.cwd);
        let mut task = Self {
            preparing,
            adapter,
            request,
            breakpoints,
            spec,
            root: real(root),
            tests,
            shell: Default::default(),
            prepared: Default::default(),
        };
        task.read_shell()?;
        Ok(task)
    }

    /// Whether Flux knows how to start the adapter: it is its own, or the project's with a few
    /// arguments changed.
    pub(in crate::services::preparing) fn is_own(&self) -> bool {
        let ours = AdapterRegistry::default();
        let known = ours.get(&self.adapter.id);
        !matches!(self.adapter.origin, AdapterOrigin::Plugin(_))
            && known.is_some_and(|known| known.command == self.adapter.command)
    }

    /// The program runs already: nothing is built and started.
    pub(in crate::services::preparing) fn attaches(&self) -> bool {
        attaches(self.request) || self.adapter.start == StartKind::Attach
    }

    /// The command is a file nothing else is known about: neither its name nor the configuration
    /// tells the language.
    pub(in crate::services::preparing) fn is_only_a_file(&self) -> bool {
        let named = |debug: &RunDebug| debug.adapter.is_some();
        self.is_own()
            && self.adapter.id == "codelldb"
            && !self.attaches()
            && !self.request.config.debug.as_ref().is_some_and(named)
            && program_name(&self.spec.program) != "cargo"
    }

    // --- The user's shell ---

    /// A run starts its program out of the login shell. What is looked for before a session is
    /// looked for in the same variables.
    fn read_shell(&mut self) -> Result<(), DebugError> {
        self.shell = std::env::vars_os()
            .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
            .collect();
        if cfg!(unix) {
            // The `env` of macOS before 12.4 knows no `-0`.
            for keys in [&["-0".to_string()][..], &[]] {
                let said = self.ask("/usr/bin/env", keys, &self.spec.cwd)?;
                let read = environment::read(&said.unwrap_or_default());
                if !read.is_empty() {
                    self.shell.extend(read);
                    break;
                }
            }
        }
        self.shell.extend(self.spec.env.iter().cloned());
        Ok(())
    }

    /// Where `program` is, as the shell finds it: a file from the command's folder, or a name of
    /// `PATH`.
    pub(in crate::services::preparing) fn find(&self, program: &str) -> Option<PathBuf> {
        if program.contains('/') || cfg!(windows) && program.contains('\\') {
            let path = self.spec.cwd.join(program);
            let exe = PathBuf::from(format!("{}.exe", path.display()));
            return match path.is_file() {
                true => Some(path),
                false => (cfg!(windows) && exe.is_file()).then_some(exe),
            };
        }
        let path =
            |key: &String| key == "PATH" || cfg!(windows) && key.eq_ignore_ascii_case("path");
        let (_, path) = self.shell.iter().find(|(key, _)| path(key))?;
        find_in_path(program, path.as_ref())
    }

    /// [`Self::find`] for a program the language can't do without.
    pub(in crate::services::preparing) fn needs(
        &self,
        program: &str,
    ) -> Result<PathBuf, DebugError> {
        self.find(program)
            .ok_or_else(|| DebugError::MissingProgram(program.to_string()))
    }

    // --- Programs before the session ---

    /// Runs a program out of the login shell, as a run does; `line` gets what it prints. `true` — it
    /// went well.
    pub(in crate::services::preparing) fn run(
        &self,
        program: &str,
        args: &[String],
        cwd: &Path,
        line: impl FnMut(OutputKind, &str),
    ) -> Result<bool, DebugError> {
        let command = self.command((program, args), cwd, &[]);
        self.preparing
            .run(command, line)
            .map(|status| status.success())
    }

    fn command(
        &self,
        (program, args): (&str, &[String]),
        cwd: &Path,
        env: &[(&str, &str)],
    ) -> Command {
        let (shell, args) = login_shell_command(program, args);
        let mut command = Command::new(shell);
        command
            .args(args)
            .current_dir(cwd)
            .envs(working_folder(cwd))
            .envs(env.iter().map(|(key, value)| (key, value)))
            .envs(self.spec.env.iter().cloned());
        command
    }

    /// What a program prints; none — it failed.
    pub(in crate::services::preparing) fn ask(
        &self,
        program: &str,
        args: &[String],
        cwd: &Path,
    ) -> Result<Option<String>, DebugError> {
        let said = self.ask_raw(program, args, cwd)?;
        Ok(said.map(|said| String::from_utf8_lossy(&said).into_owned()))
    }

    /// [`Self::ask`] for what may be printed in another encoding than UTF-8.
    pub(in crate::services::preparing) fn ask_raw(
        &self,
        program: &str,
        args: &[String],
        cwd: &Path,
    ) -> Result<Option<Vec<u8>>, DebugError> {
        let mut said = Vec::new();
        let command = self.command((program, args), cwd, &[]);
        let status = self.preparing.run_raw(command, |kind, piece| {
            if kind == OutputKind::Stdout {
                said.extend_from_slice(piece);
            }
        })?;
        Ok(status.success().then_some(said))
    }

    /// Runs a build, with `env` where the command doesn't say otherwise: its output is shown. `take`
    /// keeps a line for itself.
    pub(in crate::services::preparing) fn build(
        &self,
        command: (&str, &[String]),
        cwd: &Path,
        env: &[(&str, &str)],
        mut take: impl FnMut(OutputKind, &str) -> bool,
    ) -> Result<(), DebugError> {
        self.preparing.step(StartStep::Building);
        let command = self.command(command, cwd, env);
        let status = self.preparing.run(command, |kind, line| {
            if !take(kind, line) {
                self.preparing.output(&format!("{line}\n"));
            }
        })?;
        match status.success() {
            true => Ok(()),
            false => Err(DebugError::Build {
                code: status.code(),
            }),
        }
    }

    /// What the configuration runs before its command, once.
    pub(in crate::services::preparing) fn pre_launch(&self) -> Result<(), DebugError> {
        let Some((program, args)) = &self.spec.pre_launch else {
            return Ok(());
        };
        if self.prepared.replace(true) {
            return Ok(());
        }
        self.needs(program)?;
        self.build((program, args), &self.spec.cwd, &[], |_, _| false)
    }

    /// A line of Flux's own in the console.
    pub(in crate::services::preparing) fn warn(&self, text: &str) {
        self.preparing.output(&format!("{text}\n"));
    }

    // --- The adapter ---

    fn progress(&self) -> impl Fn(Progress) + Sync {
        let preparing = self.preparing;
        move |Progress { text, fraction }| {
            preparing.step(StartStep::Installing { text, fraction });
        }
    }

    pub(in crate::services::preparing) fn installed<T>(
        &self,
        result: Result<T, String>,
    ) -> Result<T, DebugError> {
        result.map_err(|reason| match self.preparing.canceled() {
            true => DebugError::Canceled,
            false => DebugError::NotInstalled {
                adapter: self.adapter.name.clone(),
                reason,
            },
        })
    }

    /// The adapter Flux installs by `recipe`: its entry.
    pub(in crate::services::preparing) fn install(
        &self,
        recipe: &Install,
        python: Option<PythonVersion>,
    ) -> Result<PathBuf, DebugError> {
        let (id, progress) = (&self.adapter.id, self.progress());
        let cancel = self.preparing.cancel_flag();
        self.installed(match python {
            Some(python) => install::tool_for_python(id, recipe, python, &progress, cancel),
            None => install::tool(id, recipe, &progress, cancel),
        })
    }

    /// The Node.js Flux has for itself.
    pub(in crate::services::preparing) fn own_node(&self) -> Result<PathBuf, DebugError> {
        self.installed(install::node(
            &self.progress(),
            self.preparing.cancel_flag(),
        ))
    }

    /// What stands for the places in the adapter's words; `entry` — of what Flux has installed.
    pub(in crate::services::preparing) fn filling(
        &self,
        entry: Option<&Path>,
    ) -> Result<Filling, DebugError> {
        let listens = (self.adapter.args.iter()).any(|arg| arg.contains("{port}"));
        Ok(Filling {
            port: listens.then(free_port).transpose()?,
            adapter_dir: entry.and_then(install::tool_dir),
            ..Filling::new(&self.root, &self.spec)
        })
    }

    /// The adapter's own arguments.
    pub(in crate::services::preparing) fn args(&self, filling: &Filling) -> Vec<String> {
        let args = self.adapter.args.iter();
        args.map(|arg| filling.text(arg)).collect()
    }

    /// The variables of the command, as an adapter takes them. `more` is what the command's own tool
    /// adds: it has seen the configuration's variables and has the last word, as in a run.
    pub(in crate::services::preparing) fn env(&self, more: &[(String, String)]) -> Value {
        let all = self.spec.env.iter().chain(more).cloned();
        let all: Map<String, Value> = all.map(|(key, value)| (key, value.into())).collect();
        Value::Object(all)
    }

    /// The files with breakpoints that are on, by their real paths.
    pub(in crate::services::preparing) fn marked_files(&self) -> Vec<PathBuf> {
        let on = self.breakpoints.iter().filter(|point| point.enabled);
        let mut files: Vec<PathBuf> = on
            .filter_map(|point| canonicalize(&point.path).ok())
            .collect();
        files.sort();
        files.dedup();
        files
    }

    /// The session: `told` over what the adapter is always told, the configuration's own words over
    /// everything.
    pub(in crate::services::preparing) fn launch(&self, told: Told) -> DebugLaunch {
        let debug = self.request.config.debug.as_ref();
        let filling = &told.filling;
        let mut arguments = filling.value(&self.adapter.arguments);
        deep_merge(&mut arguments, &told.arguments);
        // js-debug reads there, too, what it is asked to do, and launches unless it is told.
        let request = if self.attaches() { "attach" } else { "launch" };
        deep_merge(&mut arguments, &json!({ "request": request }));
        if let Some(over) = debug.and_then(|debug| debug.arguments.as_ref()) {
            deep_merge(&mut arguments, &filling.value(over));
        }
        // As a run's program: with the variables of the user's shell, and what it starts has them
        // too.
        let (program, args) = login_shell_command(&told.program, &told.args);
        DebugLaunch {
            adapter: self.adapter.id.clone(),
            root: self.request.root.clone(),
            program: program.into(),
            args,
            env: working_folder(&told.cwd)
                .into_iter()
                .chain(self.adapter.env.clone())
                .collect(),
            cwd: told.cwd,
            transport: filling
                .port
                .map_or(Transport::Stdio, |port| Transport::Tcp { port }),
            start: match self.attaches() {
                true => StartKind::Attach,
                false => StartKind::Launch,
            },
            arguments,
            page: told.page,
            shares_output: told.shares_output,
        }
    }
}

/// A shell keeps the `PWD` it is given while that is the same folder, and Go trusts it: one with a
/// link in it would take Go out of its module, whose path here is the real one.
fn working_folder(cwd: &Path) -> Option<(String, String)> {
    cfg!(unix).then(|| ("PWD".to_string(), cwd.to_string_lossy().into_owned()))
}

fn attaches(request: &DebugRequest) -> bool {
    request.config.debug.as_ref().is_some_and(|it| it.attach)
}
