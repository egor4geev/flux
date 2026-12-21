use std::env;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::install;
use crate::position::uri_from_path;
use crate::services::config::{Launch, ServerConfig, search_path};

/// In a server's arguments, settings and options: the folder Flux installed the server in, e.g.
/// `{server-dir}/node_modules/typescript/lib` for the TypeScript it bundles. A server that names it
/// runs only as Flux installed it: a copy elsewhere on the machine may be another major version.
pub const SERVER_DIR: &str = "{server-dir}";

/// In a server's arguments, settings and options (plugin API 0.4): the project's root folder, the
/// server's workspace folder — ESLint's `workspaceFolder`.
pub const ROOT: &str = "{root}";

/// The same as a `file://` URI.
pub const ROOT_URI: &str = "{root-uri}";

/// [`Launch`] for `config` started as `program` in `root`:
/// - [`SERVER_DIR`], [`ROOT`] and [`ROOT_URI`] are filled in its arguments, options and settings;
/// - pyright gets the project's virtual environment as `python.pythonPath` — otherwise it resolves
///   imports against whatever `python3` is first in `PATH`, and installed packages are "missing";
/// - typescript-language-server gets the TypeScript installed next to it as the fallback, used when
///   the project has no `node_modules/typescript` of its own;
/// - an npm server installed by Flux runs with Flux's Node.js first in `PATH`, and the tools Flux
///   installed for servers (shellcheck) are at the end of it.
pub(crate) fn launch(config: &ServerConfig, root: &Path, program: &Path) -> Launch {
    let settings = workspace_settings(config, root);
    let mut initialization_options = config.initialization_options.clone();
    let mut args = config.args.clone();
    for (placeholder, value) in placeholders(config, root) {
        if let Some(options) = initialization_options.as_mut() {
            fill_placeholder(options, placeholder, &value);
        }
        for arg in &mut args {
            *arg = arg.replace(placeholder, &value);
        }
    }
    if config.name == "typescript-language-server"
        && let Some(lib) = typescript_beside(program)
    {
        let options = initialization_options.get_or_insert_with(|| json!({}));
        // The user's own options may hold anything: only an object takes the key.
        if options.is_object()
            && matches!(options.get("tsserver"), None | Some(Value::Object(_)))
            && options["tsserver"]["fallbackPath"].is_null()
        {
            options["tsserver"]["fallbackPath"] = json!(lib);
        }
    }
    let node = install::node_bin_for(config, program);
    let dirs = node
        .iter()
        .cloned()
        .chain(
            search_path()
                .into_iter()
                .filter(|dir| dir.is_dir() && Some(dir) != node.as_ref()),
        )
        .chain(install::tool_dirs());
    Launch {
        path: env::join_paths(dirs).unwrap_or_default(),
        args,
        settings,
        initialization_options,
    }
}

/// What the placeholders of `config` started in `root` stand for: [`ROOT`] and [`ROOT_URI`], and
/// [`SERVER_DIR`] once Flux installed the server.
fn placeholders(config: &ServerConfig, root: &Path) -> Vec<(&'static str, String)> {
    let mut values = vec![
        (ROOT, root.to_string_lossy().into_owned()),
        (ROOT_URI, uri_from_path(root).as_str().to_string()),
    ];
    if config.uses_server_dir()
        && let Some(dir) = install::installed_dir(config)
    {
        values.push((SERVER_DIR, dir.to_string_lossy().into_owned()));
    }
    values
}

/// `placeholder` in every string of `value` replaced by `with`.
fn fill_placeholder(value: &mut Value, placeholder: &str, with: &str) {
    match value {
        Value::String(text) if text.contains(placeholder) => {
            *text = text.replace(placeholder, with)
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| fill_placeholder(item, placeholder, with)),
        Value::Object(map) => map
            .values_mut()
            .for_each(|item| fill_placeholder(item, placeholder, with)),
        _ => {}
    }
}

/// The answers to `workspace/configuration` of `config` started in `root` (an object; sections
/// are looked up in it): its settings with the placeholders filled ([`ROOT`], [`ROOT_URI`],
/// [`SERVER_DIR`]), and pyright gets the project's virtual environment as `python.pythonPath` when
/// the settings don't name an interpreter. Also what a running server takes when the user changes
/// its settings.
pub fn workspace_settings(config: &ServerConfig, root: &Path) -> Value {
    let mut settings = match &config.settings {
        Some(Value::Object(map)) => Value::Object(map.clone()),
        _ => json!({}),
    };
    for (placeholder, value) in placeholders(config, root) {
        fill_placeholder(&mut settings, placeholder, &value);
    }
    if config.name == "pyright"
        && matches!(settings.get("python"), None | Some(Value::Object(_)))
        && settings["python"]["pythonPath"].is_null()
        && let Some(python) = python_interpreter(root, env::var_os("VIRTUAL_ENV").as_deref())
    {
        settings["python"]["pythonPath"] = json!(python);
    }
    settings
}

/// The Python interpreter of the project's virtual environment: `.venv`, `venv` or `env` in the
/// root (a directory with `pyvenv.cfg`), otherwise the activated one (`VIRTUAL_ENV`).
fn python_interpreter(root: &Path, activated: Option<&std::ffi::OsStr>) -> Option<String> {
    let interpreter = |venv: &Path| {
        let python = venv_python(venv);
        (venv.join("pyvenv.cfg").is_file() && python.exists())
            .then(|| python.to_string_lossy().into_owned())
    };
    [".venv", "venv", "env"]
        .iter()
        .find_map(|name| interpreter(&root.join(name)))
        .or_else(|| activated.and_then(|venv| interpreter(Path::new(venv))))
}

/// The interpreter of a virtual environment: `bin/python`, on Windows `Scripts\python.exe`.
fn venv_python(venv: &Path) -> PathBuf {
    if cfg!(windows) {
        venv.join("Scripts").join("python.exe")
    } else {
        venv.join("bin").join("python")
    }
}

/// `node_modules/typescript/lib` next to the typescript-language-server that runs as `program`
/// (`…/node_modules/.bin/typescript-language-server`), if TypeScript was installed with it.
fn typescript_beside(program: &Path) -> Option<String> {
    let node_modules = program.parent()?.parent()?;
    let lib = node_modules.join("typescript").join("lib");
    lib.join("tsserver.js")
        .is_file()
        .then(|| lib.to_string_lossy().into_owned())
}

/// The part of `settings` a `workspace/configuration` item asks for: `section` is a dotted path
/// (`python.analysis`); no section — all of them; nothing there — `null`.
pub(crate) fn settings_section(settings: &Value, section: Option<&str>) -> Value {
    let Some(section) = section.filter(|section| !section.is_empty()) else {
        return settings.clone();
    };
    section
        .split('.')
        .try_fold(settings, |value, key| value.get(key))
        .cloned()
        .unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{default_servers, server};
    use crate::services::config::with_user_settings;
    use std::collections::BTreeMap;
    use std::fs;

    #[test]
    fn settings_sections_by_dotted_path() {
        let settings = json!({ "python": { "pythonPath": "/p", "analysis": { "mode": "x" } } });
        assert_eq!(
            settings_section(&settings, Some("python.analysis")),
            json!({ "mode": "x" })
        );
        assert_eq!(
            settings_section(&settings, Some("python.pythonPath")),
            json!("/p")
        );
        assert_eq!(settings_section(&settings, Some("yaml")), Value::Null);
        assert_eq!(
            settings_section(&settings, Some("python.nope.deeper")),
            Value::Null
        );
        assert_eq!(settings_section(&settings, None), settings);
        assert_eq!(settings_section(&settings, Some("")), settings);
    }

    /// An empty interpreter where a virtual environment in `dir` has it.
    fn python_file(dir: &Path) {
        let python = venv_python(dir);
        fs::create_dir_all(python.parent().unwrap()).unwrap();
        fs::write(python, "").unwrap();
    }

    #[test]
    fn python_virtual_environment_of_the_project() {
        let root = tempfile::tempdir().unwrap();
        let venv = |dir: &Path| {
            python_file(dir);
            fs::write(dir.join("pyvenv.cfg"), "home = /usr/bin").unwrap();
        };
        assert_eq!(python_interpreter(root.path(), None), None);
        // A directory named `env` without pyvenv.cfg is not an environment.
        python_file(&root.path().join("env"));
        assert_eq!(python_interpreter(root.path(), None), None);

        let activated = tempfile::tempdir().unwrap();
        venv(activated.path());
        let expected = venv_python(activated.path());
        assert_eq!(
            python_interpreter(root.path(), Some(activated.path().as_os_str())),
            Some(expected.to_string_lossy().into_owned())
        );
        // The project's own environment wins over the activated one.
        venv(&root.path().join(".venv"));
        let expected = venv_python(&root.path().join(".venv"));
        assert_eq!(
            python_interpreter(root.path(), Some(activated.path().as_os_str())),
            Some(expected.to_string_lossy().into_owned())
        );

        let configs = default_servers();
        let pyright = configs.iter().find(|c| c.name == "pyright").unwrap();
        let launch = launch(pyright, root.path(), Path::new("/bin/pyright-langserver"));
        assert_eq!(
            settings_section(&launch.settings, Some("python.pythonPath")),
            json!(expected.to_string_lossy())
        );
        let ruff = configs.iter().find(|c| c.name == "ruff").unwrap();
        let launch = super::launch(ruff, root.path(), Path::new("/bin/ruff"));
        assert_eq!(launch.settings, json!({}));
    }

    #[test]
    fn typescript_next_to_the_server_is_its_fallback() {
        let prefix = tempfile::tempdir().unwrap();
        let bin = prefix.path().join("node_modules").join(".bin");
        fs::create_dir_all(&bin).unwrap();
        let program = bin.join("typescript-language-server");
        fs::write(&program, "").unwrap();
        let configs = default_servers();
        let config = configs
            .iter()
            .find(|c| c.name == "typescript-language-server")
            .unwrap();
        // Without TypeScript next to it: no options.
        assert_eq!(
            launch(config, prefix.path(), &program).initialization_options,
            None
        );
        let lib = prefix
            .path()
            .join("node_modules")
            .join("typescript")
            .join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(lib.join("tsserver.js"), "").unwrap();
        let options = launch(config, prefix.path(), &program).initialization_options;
        assert_eq!(
            options,
            Some(json!({ "tsserver": { "fallbackPath": lib.to_string_lossy() } }))
        );
    }

    #[test]
    fn the_users_python_interpreter_wins_over_the_projects() {
        let root = tempfile::tempdir().unwrap();
        let venv = root.path().join(".venv");
        python_file(&venv);
        fs::write(venv.join("pyvenv.cfg"), "home = /usr/bin").unwrap();
        let pyright = server("pyright", "pyright-langserver", &[], &["py"], &[]);
        let found = workspace_settings(&pyright, root.path());
        let python = if cfg!(windows) {
            r".venv\Scripts\python.exe"
        } else {
            ".venv/bin/python"
        };
        assert!(
            found["python"]["pythonPath"]
                .as_str()
                .unwrap()
                .ends_with(python)
        );
        let own = with_user_settings(
            pyright.clone(),
            &json!({ "settings": { "python": { "pythonPath": "/usr/bin/python3" } } }),
        )
        .unwrap();
        assert_eq!(
            workspace_settings(&own, root.path())["python"]["pythonPath"],
            json!("/usr/bin/python3")
        );
        // A section that isn't an object is left alone (no panic).
        let odd = with_user_settings(pyright, &json!({ "settings": { "python": "x" } })).unwrap();
        assert_eq!(workspace_settings(&odd, root.path())["python"], json!("x"));
    }

    #[test]
    fn the_server_dir_fills_in_everywhere_and_keeps_the_server_flux_installed() {
        let mut config = ServerConfig {
            name: "vue-language-server".into(),
            command: "vue-language-server".into(),
            args: vec!["--stdio".into()],
            extensions: vec!["vue".into()],
            file_names: Vec::new(),
            file_patterns: Vec::new(),
            initialization_options: Some(json!({
                "typescript": { "tsdk": "{server-dir}/node_modules/typescript/lib" },
                "vue": { "hybridMode": false },
            })),
            settings: None,
            install: None,
            env: BTreeMap::new(),
            secondary: false,
            activation: None,
        };
        assert!(config.uses_server_dir());
        // A copy on the machine never stands in for Flux's own.
        assert_eq!(config.resolve_system_command(), None);
        let mut options = config.initialization_options.clone().unwrap();
        fill_placeholder(&mut options, SERVER_DIR, "/servers/vue");
        assert_eq!(
            options["typescript"]["tsdk"],
            json!("/servers/vue/node_modules/typescript/lib")
        );
        assert_eq!(options["vue"]["hybridMode"], json!(false));
        config.initialization_options = None;
        config.args = vec!["--probe".into(), ".,{server-dir}".into()];
        assert!(config.uses_server_dir());
        config.args = vec!["--stdio".into()];
        assert!(!config.uses_server_dir());
    }

    #[test]
    fn the_root_fills_in_as_a_path_and_as_a_uri() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("my project");
        fs::create_dir_all(&root).unwrap();
        let mut config = server("eslint", "eslint-ls", &["--root={root}"], &["js"], &[]);
        config.settings = Some(json!({
            "workspaceFolder": { "uri": "{root-uri}", "name": "{root}" },
            "nodePath": "{root}/node_modules",
            "list": ["{root-uri}/a"],
            "other": 1,
        }));
        config.initialization_options = Some(json!({ "root": "{root}" }));
        let path = root.to_string_lossy().into_owned();
        let uri = uri_from_path(&root).as_str().to_string();
        assert!(
            uri.starts_with("file:///") && uri.ends_with("/my%20project"),
            "{uri}"
        );
        let settings = workspace_settings(&config, &root);
        assert_eq!(
            settings["workspaceFolder"],
            json!({ "uri": uri, "name": path })
        );
        assert_eq!(settings["nodePath"], json!(format!("{path}/node_modules")));
        assert_eq!(settings["list"], json!([format!("{uri}/a")]));
        assert_eq!(settings["other"], json!(1));
        let launch = launch(&config, &root, Path::new("/bin/eslint-ls"));
        assert_eq!(launch.args, [format!("--root={path}")]);
        assert_eq!(launch.initialization_options, Some(json!({ "root": path })));
        assert_eq!(launch.settings, settings);
        // `{root}` isn't a server of Flux's own: a copy on the machine runs.
        assert!(!config.uses_server_dir());
    }
}
