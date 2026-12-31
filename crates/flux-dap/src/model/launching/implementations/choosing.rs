use flux_run::{RunConfig, RunLanguage, split_command_line};

use crate::api::{AdapterOrigin, DebugAdapter};
use crate::model::adapters::AdapterRegistry;
use crate::model::launching::{is_python, runs_something};

/// Files of a project that prepare it, and aren't it.
const CHORES: &[&str] = &["gradlew", "mvnw", "configure", "bootstrap", "autogen"];

/// The adapter `config` is debugged with; none — there is nothing to debug in it. A button asks this
/// whenever it is drawn: neither the disk nor the shell is touched.
pub fn adapter_for<'a>(
    adapters: &'a AdapterRegistry,
    config: &RunConfig,
) -> Option<&'a DebugAdapter> {
    if let Some(id) = config.debug.as_ref().and_then(|it| it.adapter.as_deref()) {
        return adapters.get(id);
    }
    let (program, args) = match config.args.is_empty() {
        true => split_command_line(&config.command).ok()?,
        false => (config.command.trim().to_string(), config.args.clone()),
    };
    let name = program_name(&program);
    let runs = runs_something(name, &args);
    // A plugin's or a project's before Flux's own.
    let named = adapters.all().iter().rev().find(|adapter| {
        let ours = AdapterRegistry::is_own(&adapter.id) && !is_plugins(adapter);
        // Of the languages alone only what runs something is meant.
        let by_language = !ours && adapter.programs.is_empty();
        match by_language {
            true => runs && language(config).is_some_and(|it| speaks(adapter, it)),
            false => adapter.programs.iter().any(|known| known == name) && (runs || !ours),
        }
    });
    named.or_else(|| {
        // The names Flux can't list.
        let known = (adapters.all().iter())
            .any(|adapter| adapter.programs.iter().any(|known| known == name));
        match known || !runs {
            true => None,
            false => adapters.get(own_adapter(&program, name, config)?),
        }
    })
}

fn is_plugins(adapter: &DebugAdapter) -> bool {
    matches!(adapter.origin, AdapterOrigin::Plugin(_))
}

/// Flux's adapter for a program that is a file, or a Python with its version.
fn own_adapter(program: &str, name: &str, config: &RunConfig) -> Option<&'static str> {
    if is_python(name) {
        return Some("debugpy");
    }
    if !program.contains(['/', '\\']) || CHORES.contains(&name) {
        return None;
    }
    match name.rsplit_once('.') {
        Some((_, "py")) => Some("debugpy"),
        Some((_, "js" | "mjs" | "cjs")) => Some("js-debug"),
        // `app-1.2` is a program, too.
        Some((_, end)) if !end.starts_with(|c: char| c.is_ascii_digit()) && end != "out" => None,
        _ => match config.language {
            RunLanguage::Go => Some("delve"),
            RunLanguage::Python => Some("debugpy"),
            RunLanguage::JavaScript => Some("js-debug"),
            RunLanguage::Shell | RunLanguage::Make => None,
            RunLanguage::Rust | RunLanguage::Cpp | RunLanguage::Generic => Some("codelldb"),
        },
    }
}

/// The language of the configuration as plugins call it.
fn language(config: &RunConfig) -> Option<&'static [&'static str]> {
    Some(match config.language {
        RunLanguage::Rust => &["rust"],
        RunLanguage::JavaScript => &["javascript", "typescript"],
        RunLanguage::Python => &["python"],
        RunLanguage::Go => &["go"],
        RunLanguage::Cpp => &["c", "cpp"],
        RunLanguage::Shell => &["shell", "bash"],
        RunLanguage::Make | RunLanguage::Generic => return None,
    })
}

fn speaks(adapter: &DebugAdapter, languages: &[&str]) -> bool {
    let mut own = adapter.languages.iter();
    own.any(|language| languages.contains(&language.as_str()))
}

/// `python3` of `/usr/bin/python3` and `python3.exe`.
pub(crate) fn program_name(program: &str) -> &str {
    let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let end = file.len().saturating_sub(4);
    match (file.get(..end), file.get(end..)) {
        (Some(name), Some(end))
            if [".exe", ".cmd", ".bat"]
                .iter()
                .any(|it| end.eq_ignore_ascii_case(it)) =>
        {
            name
        }
        _ => file,
    }
}

#[cfg(test)]
mod tests {
    use flux_run::RunDebug;

    use super::*;

    fn php() -> AdapterRegistry {
        let adapter = DebugAdapter {
            id: "php".into(),
            programs: vec!["php".into()],
            origin: AdapterOrigin::Project,
            ..AdapterRegistry::default().get("debugpy").unwrap().clone()
        };
        AdapterRegistry::default().with([adapter])
    }

    fn chosen(command: &str, debug: Option<RunDebug>) -> Option<String> {
        let mut config = RunConfig::new_project("proj-1", "Server");
        config.command = command.into();
        config.debug = debug;
        adapter_for(&php(), &config).map(|adapter| adapter.id.clone())
    }

    #[test]
    fn the_program_of_the_command_tells_the_adapter() {
        for (command, adapter) in [
            ("php index.php", Some("php")),
            ("/usr/bin/php -S :80", Some("php")),
            ("'C:\\php\\php.exe' a.php", Some("php")),
            ("phpunit tests", None),
            ("'unclosed", None),
            ("node server.js", Some("js-debug")),
            (
                "'C:\\Program Files\\nodejs\\npm.CMD' run dev",
                Some("js-debug"),
            ),
            ("node_modules/.bin/vitest run", Some("js-debug")),
            ("npm install", None),
            ("bun run dev", None),
            ("deno run x.ts", None),
            (".venv/bin/python -m app", Some("debugpy")),
            (".venv\\\\Scripts\\\\pytest.exe", Some("debugpy")),
            ("python3.12 x.py", Some("debugpy")),
            ("python3.12 -m pip list", None),
            ("./manage.py runserver", Some("debugpy")),
            ("cargo run", Some("codelldb")),
            ("cargo build", None),
            ("/opt/homebrew/opt/rustup/bin/cargo test", Some("codelldb")),
            ("./build/app --fast", Some("codelldb")),
            ("build\\\\Debug\\\\app.exe", Some("codelldb")),
            ("./a.out", Some("codelldb")),
            ("./app-1.2", Some("codelldb")),
            ("./run.sh", None),
            ("./gradlew run", None),
            ("make run", None),
            ("cmake --build build", None),
            ("go run .", Some("delve")),
            ("go build ./...", None),
            ("ls", None),
        ] {
            assert_eq!(chosen(command, None).as_deref(), adapter, "{command}");
        }
    }

    #[test]
    fn a_configuration_may_name_its_adapter() {
        let named = |id: &str| RunDebug {
            adapter: Some(id.into()),
            ..RunDebug::default()
        };
        let own = chosen("./serve", Some(named("php")));
        assert_eq!(own.as_deref(), Some("php"));
        assert_eq!(chosen("php index.php", Some(named("no-such"))), None);
    }

    #[test]
    fn a_plugins_adapter_comes_first_and_by_its_language_too() {
        let ours = AdapterRegistry::default();
        let plugins = |id: &str, programs: &[&str]| DebugAdapter {
            id: id.into(),
            programs: programs.iter().map(|name| name.to_string()).collect(),
            origin: AdapterOrigin::Plugin("test.debug".into()),
            ..ours.get("debugpy").unwrap().clone()
        };
        let mut config = RunConfig::new_project("proj-1", "App");
        config.language = RunLanguage::Python;
        let id = |config: &RunConfig, adapter: DebugAdapter| {
            let registry = AdapterRegistry::default().with([adapter]);
            adapter_for(&registry, config).map(|adapter| adapter.id.clone())
        };
        config.command = "python x.py".into();
        assert_eq!(
            id(&config, plugins("py", &["python"])).as_deref(),
            Some("py")
        );
        assert_eq!(id(&config, plugins("py", &[])).as_deref(), Some("py"));
        config.command = "python -m pip install x".into();
        assert_eq!(id(&config, plugins("py", &[])), None);
        config.language = RunLanguage::Go;
        config.command = "./svc/app".into();
        assert_eq!(
            id(&config, plugins("py", &["python"])).as_deref(),
            Some("delve")
        );
    }
}
