//! The debug adapters of the manifest, checked and read.

use crate::api::DebugAdapterSpec;
use crate::model::manifest::{
    ManifestError, RawDebugAdapter, RawInstall, check_relative, is_valid_id, toml_to_json, unique,
};

/// The systems an archive may be for, as `assets` calls them.
const SYSTEMS: &[&str] = &[
    "any",
    "macos-aarch64",
    "macos-x86_64",
    "windows-aarch64",
    "windows-x86_64",
    "linux-aarch64",
    "linux-x86_64",
];

/// Where `install` has put the adapter.
const FOLDER: &str = "{adapter-dir}";

/// The folders next to it that Flux keeps its own tools in.
const TAKEN: &[&str] = &["node", "shellcheck"];

/// Checks the adapters of a manifest: who they are, what they debug, how they are started.
pub(in crate::model::manifest) fn check_adapters(
    raw: Vec<RawDebugAdapter>,
) -> Result<Vec<DebugAdapterSpec>, ManifestError> {
    unique(
        "debug adapter",
        raw.iter().map(|adapter| adapter.id.as_str()),
    )?;
    raw.into_iter().map(check).collect()
}

fn check(raw: RawDebugAdapter) -> Result<DebugAdapterSpec, ManifestError> {
    let id = raw.id;
    let error = |why: &str| Err(ManifestError(format!("debug adapter \"{id}\": {why}")));
    // It is the name of a folder too.
    if !is_valid_id(&id) {
        return error("the id is lowercase letters and digits, words joined by \"-\" or \".\"");
    }
    if raw.command.trim().is_empty() {
        return error("no command");
    }
    if raw.programs.is_empty() && raw.languages.is_empty() {
        return error("which commands it debugs — `programs` or `languages`");
    }
    if raw.languages.is_empty() && raw.extensions.is_empty() {
        return error("which files have breakpoints — `languages` or `extensions`");
    }
    if (raw.extensions.iter()).any(|extension| extension.starts_with('.')) {
        return error("extensions go without the dot (\"php\", not \".php\")");
    }
    if (raw.programs.iter()).any(|name| name.trim().is_empty() || name.contains(['/', '\\', ' '])) {
        return error("`programs` are names, without folders and arguments (\"php\")");
    }
    match &raw.install {
        Some(_) if TAKEN.contains(&id.as_str()) => {
            return error("Flux installs a tool of its own under this id, take another one");
        }
        Some(install) => check_install(&id, install)?,
        None if (raw.args.iter().chain([&raw.command])).any(|text| text.contains(FOLDER)) => {
            return error("`{adapter-dir}` is where `install` puts the adapter, and there is none");
        }
        None => {}
    }
    Ok(DebugAdapterSpec {
        name: raw.name.unwrap_or_else(|| id.clone()),
        id,
        programs: raw.programs,
        languages: raw.languages,
        extensions: (raw.extensions.iter())
            .map(|extension| extension.to_ascii_lowercase())
            .collect(),
        command: raw.command,
        args: raw.args,
        env: raw.env,
        attach: raw.attach,
        arguments: (raw.arguments).map(|table| toml_to_json(toml::Value::Table(table))),
        install: raw.install.map(RawInstall::check),
    })
}

/// A recipe of API 0.13: archives for systems Flux knows, a file inside of them.
pub(in crate::model::manifest) fn check_install(
    id: &str,
    install: &RawInstall,
) -> Result<(), ManifestError> {
    let error = |why: String| Err(ManifestError(format!("\"{id}\": install — {why}")));
    match install {
        RawInstall::GitHubArchive {
            github,
            assets,
            entry,
        } => {
            if !is_repository(github) {
                return error(format!("\"{github}\" isn't a repository (\"owner/name\")"));
            }
            if assets.is_empty() {
                return error("no `assets`".into());
            }
            if let Some(system) = assets.keys().find(|key| !SYSTEMS.contains(&key.as_str())) {
                let known = SYSTEMS.join(", ");
                return error(format!("\"{system}\" isn't a system; there are {known}"));
            }
            if let Some(asset) = assets.values().find(|asset| !is_file_name(asset)) {
                return error(format!("\"{asset}\" isn't a file of a release"));
            }
            check_relative(&format!("\"{id}\": install"), entry)
        }
        RawInstall::PyPi { pypi, entry } => {
            let named = |letter: char| letter.is_ascii_alphanumeric() || "-_.".contains(letter);
            if pypi.is_empty() || !pypi.chars().all(named) {
                return error(format!("\"{pypi}\" isn't a package of PyPI"));
            }
            check_relative(&format!("\"{id}\": install"), entry)
        }
        RawInstall::Rustup { fallback, .. } => check_install(id, fallback),
        RawInstall::Npm { .. } | RawInstall::GitHub { .. } | RawInstall::Go { .. } => Ok(()),
    }
}

/// `owner/name`.
fn is_repository(text: &str) -> bool {
    let word = |word: &str| {
        !word.is_empty()
            && word != ".."
            && (word.chars()).all(|letter| letter.is_ascii_alphanumeric() || "-_.".contains(letter))
    };
    (text.split_once('/')).is_some_and(|(owner, name)| word(owner) && word(name))
}

fn is_file_name(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains(['/', '\\']) && text != ".."
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::api::InstallSpec;
    use crate::manifest::Manifest;

    const PHP: &str = r#"
id = "test.php"
name = "PHP"
version = "1.0.0"
api = "0.13"

[[debug-adapters]]
id = "php"
name = "PHP · Xdebug"
programs = ["php"]
extensions = ["PHP", "phtml"]
command = "node"
args = ["{adapter-dir}", "--server={port}"]
env = { XDEBUG_MODE = "debug" }
arguments = { program = "{program}", args = "{args}", port = 9003 }
install = { github = "xdebug/vscode-php-debug", assets = { any = "php-debug-{version}.vsix" }, entry = "extension/out/phpDebug.js" }
"#;

    fn error(text: &str) -> String {
        Manifest::parse(text).unwrap_err().0
    }

    #[test]
    fn an_adapter_is_read_with_what_it_is_told() {
        let manifest = Manifest::parse(PHP).unwrap();
        assert!(manifest.has_contributions());
        let [php] = manifest.debug_adapters.as_slice() else {
            panic!("{:?}", manifest.debug_adapters);
        };
        assert_eq!(
            (php.id.as_str(), php.name.as_str()),
            ("php", "PHP · Xdebug")
        );
        assert_eq!(php.extensions, ["php", "phtml"]);
        assert_eq!(php.env["XDEBUG_MODE"], "debug");
        assert!(!php.attach);
        assert_eq!(
            php.arguments,
            Some(json!({ "program": "{program}", "args": "{args}", "port": 9003 }))
        );
        let Some(InstallSpec::GitHubArchive {
            repo,
            assets,
            entry,
        }) = &php.install
        else {
            panic!("{:?}", php.install);
        };
        assert_eq!(repo, "xdebug/vscode-php-debug");
        assert_eq!(assets["any"], "php-debug-{version}.vsix");
        assert_eq!(entry, "extension/out/phpDebug.js");
        // Without a name it is called by its id.
        let unnamed = PHP.replace("name = \"PHP · Xdebug\"\n", "");
        assert_eq!(
            Manifest::parse(&unnamed).unwrap().debug_adapters[0].name,
            "php"
        );
    }

    #[test]
    fn what_an_adapter_lacks_is_said() {
        let without = |line: &str| error(&PHP.replace(line, ""));
        assert_eq!(
            without("programs = [\"php\"]\n"),
            "debug adapter \"php\": which commands it debugs — `programs` or `languages`"
        );
        assert_eq!(
            without("extensions = [\"PHP\", \"phtml\"]\n"),
            "debug adapter \"php\": which files have breakpoints — `languages` or `extensions`"
        );
        assert_eq!(
            error(&PHP.replace("command = \"node\"", "command = \" \"")),
            "debug adapter \"php\": no command"
        );
        assert_eq!(
            error(&PHP.replace("id = \"php\"", "id = \"../php\"")),
            "debug adapter \"../php\": the id is lowercase letters and digits, words joined by \"-\" or \".\""
        );
        assert_eq!(
            error(&PHP.replace("[\"php\"]", "[\"bin/php\"]")),
            "debug adapter \"php\": `programs` are names, without folders and arguments (\"php\")"
        );
        assert!(error(&PHP.replace("\"PHP\"", "\".php\"")).contains("without the dot"));
        let install = PHP
            .lines()
            .find(|line| line.starts_with("install"))
            .unwrap();
        assert_eq!(
            without(install),
            "debug adapter \"php\": `{adapter-dir}` is where `install` puts the adapter, and there is none"
        );
        assert_eq!(
            error(&format!(
                "{PHP}\n[[debug-adapters]]\nid = \"php\"\ncommand = \"x\"\n"
            )),
            "two of debug adapter \"php\""
        );
        // Flux's own Node.js lies in this folder; without `install` nothing is written there.
        let node = PHP.replace("id = \"php\"", "id = \"node\"");
        assert_eq!(
            error(&node),
            "debug adapter \"node\": Flux installs a tool of its own under this id, take another one"
        );
        let kept = node.replace(install, "").replace("{adapter-dir}", "a.js");
        assert_eq!(Manifest::parse(&kept).unwrap().debug_adapters[0].id, "node");
        assert_eq!(
            error(&PHP.replace("command = \"node\"", "comand = \"node\"")),
            "unknown field `comand`"
        );
    }

    #[test]
    fn a_recipe_names_a_release_and_a_file_in_it() {
        assert_eq!(
            error(&PHP.replace("any = ", "mac = ")),
            "\"php\": install — \"mac\" isn't a system; there are any, macos-aarch64, macos-x86_64, windows-aarch64, windows-x86_64, linux-aarch64, linux-x86_64"
        );
        assert_eq!(
            error(&PHP.replace("xdebug/vscode-php-debug", "https://example.org/a.zip")),
            "\"php\": install — \"https://example.org/a.zip\" isn't a repository (\"owner/name\")"
        );
        assert!(
            error(&PHP.replace("extension/out", "../out"))
                .contains("a path in the plugin's folder")
        );
        assert!(
            error(&PHP.replace("php-debug-{version}", "a/b")).contains("isn't a file of a release")
        );
        let pip = |package: &str| {
            let install = PHP
                .lines()
                .find(|line| line.starts_with("install"))
                .unwrap();
            let recipe =
                format!("install = {{ pypi = \"{package}\", entry = \"debugpy/adapter\" }}");
            PHP.replace(install, &recipe)
        };
        let manifest = Manifest::parse(&pip("debugpy")).unwrap();
        assert_eq!(
            manifest.debug_adapters[0].install,
            Some(InstallSpec::PyPi {
                package: "debugpy".into(),
                entry: "debugpy/adapter".into()
            })
        );
        assert_eq!(
            error(&pip("debugpy==1 --pre")),
            "\"php\": install — \"debugpy==1 --pre\" isn't a package of PyPI"
        );
    }

    #[test]
    fn debugging_needs_api_13() {
        let old = PHP.replace("api = \"0.13\"", "api = \"0.12\"");
        assert_eq!(
            error(&old),
            "[[debug-adapters]] needs api = \"0.13\" or later"
        );
        // A language server may be installed by the new recipes too, from the same version on.
        let server = r#"
id = "test.server"
name = "Server"
version = "1.0.0"
api = "0.12"

[[language-servers]]
id = "zz-ls"
command = "zz-ls"
extensions = ["zz"]
install = { pypi = "zz-ls", entry = "zz_ls" }
"#;
        assert_eq!(
            error(server),
            "language server \"zz-ls\": this `install` needs api = \"0.13\" or later"
        );
        let new = server.replace("0.12", "0.13");
        assert!(
            Manifest::parse(&new).unwrap().language_servers[0]
                .install
                .is_some()
        );
    }
}
