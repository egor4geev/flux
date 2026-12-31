use crate::api::{GrammarSourceSpec, ToolWindowLocation};
use crate::model::manifest::{
    ClaudeToolSpec, CommandSpec, GrammarSpec, HelperSpec, LanguageSpec, Manifest, ManifestError,
    RawManifest, SettingSpec, ToolWindowSpec, TriggerSpec, api_at_least,
};

impl Manifest {
    /// Reads and checks a manifest. An API version Flux doesn't have is not an error here: the
    /// plugin is listed, and the registry says why it can't run.
    pub fn parse(text: &str) -> Result<Manifest, ManifestError> {
        let raw: RawManifest = toml::from_str(text).map_err(|err| {
            // "unknown field `homepage`, expected one of `id`, `name`, …": the list of every key
            // buries the mistake (docs/plugins.md lists the keys).
            let message = err.message();
            let message = match message.split_once(", expected one of") {
                Some((mistake, _)) if message.starts_with("unknown field") => mistake,
                _ => message,
            };
            ManifestError(message.to_string())
        })?;
        raw.check()
    }

    /// The command by its id.
    pub fn command(&self, id: &str) -> Option<&CommandSpec> {
        self.commands.iter().find(|command| command.id == id)
    }

    pub fn tool_window(&self, id: &str) -> Option<&ToolWindowSpec> {
        self.tool_windows.iter().find(|window| window.id == id)
    }

    /// The plugin has a page in Settings: settings of its own, a window drawn on that page
    /// (`location = "settings"`, API 0.5), or a `write` tool for agents whose question may be
    /// turned off (the switch lives there).
    pub fn has_settings_page(&self) -> bool {
        !self.settings.is_empty()
            || self
                .tool_windows
                .iter()
                .any(|window| window.location == ToolWindowLocation::Settings)
            || self.tools.iter().any(|tool| tool.write && !tool.always_ask)
    }

    pub fn setting(&self, key: &str) -> Option<&SettingSpec> {
        self.settings.iter().find(|setting| setting.key == key)
    }

    pub fn language(&self, id: &str) -> Option<&LanguageSpec> {
        self.languages.iter().find(|language| language.id == id)
    }

    pub fn grammar(&self, id: &str) -> Option<&GrammarSpec> {
        self.grammars.iter().find(|grammar| grammar.id == id)
    }

    pub fn trigger(&self, id: &str) -> Option<&TriggerSpec> {
        self.triggers.iter().find(|trigger| trigger.id == id)
    }

    /// Whether this plugin's service instance supports handling `tool-called` directly (API 0.8+).
    /// Older service plugins (e.g. FluxGram 0.2.1 on API 0.7) only handle tools in windows.
    pub fn supports_service_tools(&self) -> bool {
        self.service && api_at_least(&self.api, 0, 8)
    }

    /// Whether the plugin is built for automations bound to its targets (API 0.9+): it may get
    /// private approvals (`flow-approval`) and resolve them itself.
    pub fn supports_chat_automations(&self) -> bool {
        api_at_least(&self.api, 0, 9)
    }

    /// The plugin adds something without code: languages, servers, debug adapters, themes or icons.
    pub fn has_contributions(&self) -> bool {
        !self.languages.is_empty()
            || !self.language_servers.is_empty()
            || !self.debug_adapters.is_empty()
            || !self.themes.is_empty()
            || !self.icon_themes.is_empty()
    }

    /// The files of the plugin's folder the manifest names (queries, grammars, themes, icons), to
    /// check they are there.
    pub fn named_files(&self) -> Vec<&str> {
        let mut files: Vec<&str> = Vec::new();
        for language in &self.languages {
            files.extend(language.highlights.iter().map(String::as_str));
            files.extend(language.injections.iter().map(String::as_str));
            files.extend(language.icon.as_deref());
        }
        for grammar in &self.grammars {
            if let GrammarSourceSpec::Wasm { path, .. } = &grammar.source {
                files.push(path);
            }
        }
        files.extend(self.themes.iter().map(|theme| theme.file.as_str()));
        files.extend(self.icon_themes.iter().map(|icons| icons.file.as_str()));
        files.extend(self.tools.iter().filter_map(|tool| tool.schema.as_deref()));
        for trigger in &self.triggers {
            files.extend(trigger.settings_schema.as_deref());
            files.extend(trigger.payload_schema.as_deref());
        }
        files
    }

    /// The helper by its name (API 0.5).
    pub fn helper(&self, name: &str) -> Option<&HelperSpec> {
        self.helpers.iter().find(|helper| helper.name == name)
    }

    /// The tool for Claude by its name (API 0.5).
    pub fn tool(&self, name: &str) -> Option<&ClaudeToolSpec> {
        self.tools.iter().find(|tool| tool.name == name)
    }

    /// The tools an automation may use: not the ones that ask the person every time (API 0.12).
    pub fn automation_tools(&self) -> impl Iterator<Item = &ClaudeToolSpec> {
        self.tools.iter().filter(|tool| !tool.always_ask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{
        ActivationSpec, FolderAccess, InstallSpec, MenuLocation, MenuWhen, NotificationDisplay,
        ProjectAccess, QueryPrecedence,
    };
    use crate::manifest::{
        FolderPermission, RecordFieldKind, SettingKind, is_valid_id, is_valid_language_id,
    };
    use serde_json::Value;
    use std::path::{Path, PathBuf};

    #[test]
    fn folders_resolve_in_the_home_folder_with_the_systems_separators() {
        use flux_platform::PathStyle;
        let folder = FolderPermission {
            path: "~/.config/gh".into(),
            access: FolderAccess::Read,
        };
        assert_eq!(
            folder.resolve_in(Path::new("/Users/me"), PathStyle::Unix),
            PathBuf::from("/Users/me/.config/gh")
        );
        let home = Path::new(r"C:\Users\me");
        assert_eq!(
            folder.resolve_in(home, PathStyle::Windows),
            home.join(r".config\gh")
        );
        let windows_style = FolderPermission {
            path: r"~\.config\gh".into(),
            access: FolderAccess::Read,
        };
        assert_eq!(
            windows_style.resolve_in(home, PathStyle::Windows),
            home.join(r".config\gh")
        );
    }

    const TODO: &str = r#"
id = "flux.todo"
name = "TODO"
version = "0.1.0"
api = "0.2"
authors = ["Egor Ageev"]
description = "TODO comments."
wasm = "todo.wasm"

[permissions]
project = "read"

[[commands]]
id = "refresh"
title = "Refresh"

[[tool-windows]]
id = "todo"
title = "TODO"
icon = "icons/todo.svg"

[[settings]]
key = "patterns"
title = "Patterns"
type = "string-list"
default = ["\\bTODO\\b", "\\bFIXME\\b"]

[[settings]]
key = "scope"
title = "Scope"
type = "choice"
options = [{ value = "project", title = "Project" }, { value = "file", title = "Current File" }]
"#;

    #[test]
    fn reads_a_manifest() {
        let manifest = Manifest::parse(TODO).unwrap();
        assert_eq!(manifest.id, "flux.todo");
        assert_eq!(manifest.permissions.project, ProjectAccess::Read);
        assert_eq!(manifest.notifications, NotificationDisplay::Balloon);
        assert_eq!(manifest.command("refresh").unwrap().title, "Refresh");
        assert_eq!(
            manifest.tool_window("todo").unwrap().icon.as_deref(),
            Some("icons/todo.svg")
        );
        assert_eq!(
            manifest.setting("patterns").unwrap().default,
            serde_json::json!(["\\bTODO\\b", "\\bFIXME\\b"])
        );
        assert_eq!(
            manifest.setting("scope").unwrap().default,
            serde_json::json!("project")
        );
    }

    #[test]
    fn rejects_mistakes() {
        let bad_id = TODO.replace("flux.todo", "Flux TODO");
        assert!(Manifest::parse(&bad_id).unwrap_err().0.contains("id"));
        let unknown = format!("{TODO}\nhomepage = \"x\"");
        assert_eq!(
            Manifest::parse(&unknown).unwrap_err().0,
            "unknown field `homepage`"
        );
        let twice = format!("{TODO}\n[[commands]]\nid = \"refresh\"\ntitle = \"Again\"");
        assert!(Manifest::parse(&twice).unwrap_err().0.contains("refresh"));
        let wrong_default = TODO.replace("type = \"string-list\"", "type = \"bool\"");
        assert!(
            Manifest::parse(&wrong_default)
                .unwrap_err()
                .0
                .contains("patterns")
        );
    }

    #[test]
    fn permissions() {
        let text = TODO.replace(
            "project = \"read\"",
            "project = \"read\"\nnetwork = [\"api.github.com\", \"*.Yandex.ru\", \"localhost\"]\n\
             processes = [\"git\"]\nserver = true\nfolders = [{ path = \"~/.config/gh\" }]",
        );
        let permissions = Manifest::parse(&text).unwrap().permissions;
        assert!(permissions.allows_host("api.github.com"));
        assert!(!permissions.allows_host("github.com"));
        assert!(permissions.allows_host("yandex.ru"));
        assert!(permissions.allows_host("api.tracker.YANDEX.ru"));
        assert!(!permissions.allows_host("notyandex.ru"));
        assert!(permissions.allows_host("127.0.0.1"));
        assert!(permissions.allows_host("[::1]"));
        assert!(!permissions.any_host());
        assert!(permissions.allows_program("git"));
        assert!(permissions.allows_program("/usr/bin/git"));
        assert!(!permissions.allows_program("gh"));
        assert!(permissions.server && !permissions.terminal);
        assert_eq!(
            permissions.folders[0].resolve(Path::new("/Users/me")),
            Path::new("/Users/me/.config/gh")
        );
        assert_eq!(permissions.folders[0].access, FolderAccess::Read);
        for wrong in [
            "network = [\"https://api.github.com\"]",
            "network = [\"api.github.com/v3\"]",
            "processes = [\"/bin/sh\"]",
            "folders = [{ path = \"relative\" }]",
        ] {
            let text = TODO.replace("project = \"read\"", wrong);
            assert!(Manifest::parse(&text).is_err(), "{wrong}");
        }
        assert!(
            Manifest::parse(TODO)
                .unwrap()
                .permissions
                .network
                .is_empty()
        );
    }

    #[test]
    fn menus() {
        let with = |menu: &str| Manifest::parse(&format!("{TODO}\n[[menus]]\n{menu}"));
        let manifest =
            with("command = \"refresh\"\nlocation = \"tree\"\nwhen = \"folder\"").unwrap();
        assert_eq!(manifest.menus[0].location, MenuLocation::Tree);
        assert_eq!(manifest.menus[0].when, Some(MenuWhen::Folder));
        assert!(with("command = \"nope\"\nlocation = \"editor\"").is_err());
        assert!(with("command = \"refresh\"\nlocation = \"editor\"\nwhen = \"folder\"").is_err());
        assert!(with("command = \"refresh\"\nlocation = \"tab\"\nwhen = \"selection\"").is_err());
    }

    const RUST: &str = r#"
id = "flux.rust"
name = "Rust"
version = "0.1.0"
api = "0.2"

[[languages]]
id = "rust"
name = "Rust"
extensions = ["RS"]
aliases = ["rs"]
grammar = "rust"
highlights = "languages/rust/highlights.scm"
icon = "icons/rust.svg"
icon-color = "orange"

[[languages]]
id = "typescriptreact"
name = "TSX"
extensions = ["tsx"]
grammar = "tsx"
highlights = ["queries/javascript.scm", "queries/typescript.scm"]
precedence = "first-pattern"
lsp-id = "typescriptreact"

[[grammars]]
id = "rust"
wasm = "grammars/rust.wasm"

[[grammars]]
id = "tsx"
builtin = "tsx"

[[language-servers]]
id = "rust-analyzer"
command = "rust-analyzer"
languages = ["rust"]
initialization-options = { cargo = { features = "all" } }
install = { rustup = "rust-analyzer", fallback = { github = "rust-lang/rust-analyzer", asset = "rust-analyzer-{arch}-apple-darwin.gz", bin = "rust-analyzer" } }

[[language-servers]]
id = "pyright"
command = "pyright-langserver"
args = ["--stdio"]
extensions = ["py"]
install = { npm = ["pyright"], bin = "pyright-langserver" }

[[language-servers]]
id = "gopls"
command = "gopls"
file-names = ["go.mod"]
install = { go = "golang.org/x/tools/gopls", bin = "gopls" }

[[themes]]
file = "themes/night.toml"

[[icon-themes]]
file = "icon-themes/flux.toml"
"#;

    #[test]
    fn reads_declarative_contributions() {
        let manifest = Manifest::parse(RUST).unwrap();
        assert!(manifest.wasm.is_none());
        assert!(manifest.has_contributions());
        let rust = manifest.language("rust").unwrap();
        assert_eq!(rust.extensions, ["rs"]);
        assert_eq!(rust.highlights, ["languages/rust/highlights.scm"]);
        assert_eq!(rust.precedence, QueryPrecedence::LastPattern);
        assert_eq!(rust.lsp_id(), "rust");
        assert_eq!(rust.icon_color.as_deref(), Some("orange"));
        let tsx = manifest.language("typescriptreact").unwrap();
        assert_eq!(tsx.highlights.len(), 2);
        assert_eq!(tsx.precedence, QueryPrecedence::FirstPattern);
        assert_eq!(
            manifest.grammar("rust").unwrap().source,
            GrammarSourceSpec::Wasm {
                path: "grammars/rust.wasm".into(),
                symbol: "rust".into()
            }
        );
        assert_eq!(
            manifest.grammar("tsx").unwrap().source,
            GrammarSourceSpec::Builtin("tsx".into())
        );
        let servers = &manifest.language_servers;
        assert_eq!(
            servers[0].initialization_options,
            Some(serde_json::json!({ "cargo": { "features": "all" } }))
        );
        assert_eq!(
            servers[0].install,
            Some(InstallSpec::Rustup {
                component: "rust-analyzer".into(),
                fallback: Box::new(InstallSpec::GitHub {
                    repo: "rust-lang/rust-analyzer".into(),
                    asset: "rust-analyzer-{arch}-apple-darwin.gz".into(),
                    bin: "rust-analyzer".into(),
                }),
            })
        );
        assert_eq!(
            servers[1].install,
            Some(InstallSpec::Npm {
                packages: vec!["pyright".into()],
                bin: "pyright-langserver".into()
            })
        );
        assert_eq!(
            servers[2].install,
            Some(InstallSpec::Go {
                package: "golang.org/x/tools/gopls".into(),
                bin: "gopls".into()
            })
        );
        assert_eq!(manifest.themes[0].file, "themes/night.toml");
        assert_eq!(manifest.icon_themes[0].file, "icon-themes/flux.toml");
        let files = manifest.named_files();
        for file in [
            "languages/rust/highlights.scm",
            "icons/rust.svg",
            "grammars/rust.wasm",
            "themes/night.toml",
            "icon-themes/flux.toml",
        ] {
            assert!(files.contains(&file), "{file}");
        }
        assert!(!Manifest::parse(TODO).unwrap().has_contributions());
    }

    /// API 0.4: a language's injections and patterns of file names.
    const VUE: &str = r#"
id = "test.vue"
name = "Vue"
version = "0.1.0"
api = "0.4"

[[languages]]
id = "vue"
name = "Vue"
extensions = ["vue"]
grammar = "vue"
highlights = "languages/vue/highlights.scm"
injections = "languages/vue/injections.scm"

[[languages]]
id = "dotenv"
name = ".env"
file-names = [".env"]
file-patterns = [".env.*", "*.env", "[Dd]ocker.env[!~]"]
grammar = "vue"
highlights = "languages/dotenv/highlights.scm"
injections = ["languages/a.scm", "languages/b.scm"]

[[grammars]]
id = "vue"
wasm = "grammars/vue.wasm"
"#;

    /// API 0.4: a helper server and when it starts.
    const ESLINT: &str = r#"
id = "test.eslint"
name = "ESLint"
version = "0.1.0"
api = "0.4"

[[language-servers]]
id = "eslint"
command = "vscode-eslint-language-server"
languages = ["javascript", "vue"]
secondary = true
activation = { files = ["eslint.config.*", ".eslintrc*"], dependencies = ["eslint", "@eslint/*"] }

[[language-servers]]
id = "plain"
command = "plain"
extensions = ["zz"]
"#;

    #[test]
    fn api_04_reads_secondary_servers_and_their_activation() {
        let manifest = Manifest::parse(ESLINT).unwrap();
        let eslint = &manifest.language_servers[0];
        assert!(eslint.secondary);
        assert_eq!(
            eslint.activation,
            Some(ActivationSpec {
                files: vec!["eslint.config.*".into(), ".eslintrc*".into()],
                dependencies: vec!["eslint".into(), "@eslint/*".into()],
            })
        );
        let plain = &manifest.language_servers[1];
        assert!(!plain.secondary);
        assert_eq!(plain.activation, None);
        // Older APIs don't know the keys.
        for key in ["secondary = true\n", "activation = { files = [\"a\"] }\n"] {
            let text = ESLINT
                .replace("api = \"0.4\"", "api = \"0.3\"")
                .replace("secondary = true\n", "")
                .replace(
                    "activation = { files = [\"eslint.config.*\", \".eslintrc*\"], dependencies = [\"eslint\", \"@eslint/*\"] }\n",
                    key,
                );
            let err = Manifest::parse(&text).unwrap_err().0;
            assert!(err.contains("needs api = \"0.4\""), "{key}: {err}");
        }
        for wrong in [
            "activation = {}",
            "activation = { files = [\"tailwind.config.{js,ts}\"] }",
            "activation = { files = [\"config/eslint.js\"] }",
            "activation = { dependencies = [\"a/b/c\"] }",
            "activation = { dependencies = [\"\"] }",
            "activation = { files = [\"a\"], other = [\"b\"] }",
        ] {
            let text = ESLINT.replace(
                "activation = { files = [\"eslint.config.*\", \".eslintrc*\"], dependencies = [\"eslint\", \"@eslint/*\"] }",
                wrong,
            );
            assert!(Manifest::parse(&text).is_err(), "{wrong}");
        }
    }

    #[test]
    fn api_04_reads_injections_and_file_patterns() {
        let manifest = Manifest::parse(VUE).unwrap();
        let vue = manifest.language("vue").unwrap();
        assert_eq!(vue.injections, ["languages/vue/injections.scm"]);
        assert!(vue.file_patterns.is_empty());
        let dotenv = manifest.language("dotenv").unwrap();
        assert_eq!(
            dotenv.file_patterns,
            [".env.*", "*.env", "[Dd]ocker.env[!~]"]
        );
        assert_eq!(dotenv.injections, ["languages/a.scm", "languages/b.scm"]);
        let files = manifest.named_files();
        assert!(files.contains(&"languages/vue/injections.scm"));
        assert!(files.contains(&"languages/b.scm"));
        // A later API has them too.
        assert!(Manifest::parse(&VUE.replace("api = \"0.4\"", "api = \"0.5\"")).is_ok());
    }

    #[test]
    fn api_04_keys_need_api_04() {
        for api in ["0.3", "0.2", "next"] {
            let older = VUE.replace("api = \"0.4\"", &format!("api = \"{api}\""));
            let err = Manifest::parse(&older).unwrap_err().0;
            assert!(err.contains("unknown field `injections`"), "{api}: {err}");
            assert!(err.contains("api = \"0.4\""), "{err}");
            let patterns_only =
                older.replace("injections = \"languages/vue/injections.scm\"\n", "");
            let patterns_only = patterns_only.replace(
                "injections = [\"languages/a.scm\", \"languages/b.scm\"]\n",
                "",
            );
            let err = Manifest::parse(&patterns_only).unwrap_err().0;
            assert!(
                err.contains("unknown field `file-patterns`"),
                "{api}: {err}"
            );
        }
    }

    #[test]
    fn api_04_checks_patterns_and_paths() {
        for (right, wrong, says) in [
            ("\".env.*\"", "\"config/.env.*\"", "without folders"),
            ("\".env.*\"", "\"\"", "empty"),
            ("\"*.env\"", "\"*.[env\"", "`[` without its `]`"),
            (
                "injections = \"languages/vue/injections.scm\"",
                "injections = \"../vue/injections.scm\"",
                "a path in the plugin's folder",
            ),
        ] {
            let err = Manifest::parse(&VUE.replacen(right, wrong, 1))
                .unwrap_err()
                .0;
            assert!(err.contains(says), "{wrong}: {err}");
        }
        assert!(Manifest::parse(&VUE.replace("\"*.env\"", "\"[]x]\"")).is_ok());
    }

    #[test]
    fn rejects_contribution_mistakes() {
        for (wrong, right) in [
            ("grammar = \"rust\"", "grammar = \"nope\""),
            (
                "id = \"rust\"\nname = \"Rust\"",
                "id = \"Rust\"\nname = \"Rust\"",
            ),
            ("extensions = [\"RS\"]", "extensions = [\".rs\"]"),
            ("highlights = \"languages", "highlights = \"../languages"),
            (
                "wasm = \"grammars/rust.wasm\"",
                "wasm = \"grammars/rust.wasm\"\nbuiltin = \"rust\"",
            ),
            (
                "file = \"themes/night.toml\"",
                "file = \"/themes/night.toml\"",
            ),
            ("extensions = [\"py\"]", "extensions = []"),
            ("install = { go", "install = { goo"),
        ] {
            let text = RUST.replacen(wrong, right, 1);
            assert_ne!(text, RUST, "{wrong}");
            assert!(Manifest::parse(&text).is_err(), "{right}");
        }
        assert!(is_valid_language_id("c++"));
        assert!(is_valid_language_id("c#"));
        assert!(!is_valid_language_id("C"));
        assert!(!is_valid_language_id("a b"));
    }

    #[test]
    fn ids() {
        assert!(is_valid_id("flux.todo"));
        assert!(is_valid_id("someone.hello-world2"));
        assert!(!is_valid_id("Flux.todo"));
        assert!(!is_valid_id("flux..todo"));
        assert!(!is_valid_id("flux todo"));
        assert!(!is_valid_id(""));
    }

    /// API 0.3: settings that aren't values, commands only buttons run, Claude.
    const ACCOUNT: &str = r#"
id = "flux.yandex"
name = "Yandex"
version = "0.1.0"
api = "0.3"

[permissions]
claude = true

[[commands]]
id = "sign-in"
title = "Sign In"
palette = false

[[commands]]
id = "refresh"
title = "Refresh"

[[settings]]
key = "account"
type = "section"
title = "Account"
description = "Who is signed in."

[[settings]]
key = "account-status"
type = "status"
title = "Account"
default = "Not signed in"

[[settings]]
key = "sign-in-button"
type = "button"
title = "Sign In…"
command = "sign-in"
argument = "browser"

[[settings]]
key = "token"
type = "secret"
title = "Token"

[[settings]]
key = "minutes"
type = "integer"
title = "Minutes"
default = 5
min = 0
max = 60
"#;

    #[test]
    fn reads_the_settings_of_api_0_3() {
        let manifest = Manifest::parse(ACCOUNT).unwrap();
        assert!(manifest.permissions.claude);
        assert!(!manifest.permissions.is_empty());
        assert!(!manifest.command("sign-in").unwrap().palette);
        assert!(manifest.command("refresh").unwrap().palette);
        let kinds: Vec<&SettingKind> = manifest.settings.iter().map(|s| &s.kind).collect();
        assert_eq!(
            kinds[..4],
            [
                &SettingKind::Section,
                &SettingKind::Status,
                &SettingKind::Button {
                    command: "sign-in".into(),
                    argument: Some("browser".into()),
                },
                &SettingKind::Secret,
            ]
        );
        assert_eq!(
            manifest.setting("account-status").unwrap().default,
            Value::String("Not signed in".into())
        );
        assert!(!SettingKind::Secret.has_value());
        assert!(manifest.setting("minutes").unwrap().kind.has_value());
    }

    #[test]
    fn rejects_mistakes_in_settings_of_api_0_3() {
        let no_command = ACCOUNT.replace("command = \"sign-in\"\n", "");
        assert!(
            Manifest::parse(&no_command)
                .unwrap_err()
                .0
                .contains("a button needs a command")
        );
        let unknown = ACCOUNT.replace("command = \"sign-in\"", "command = \"log-in\"");
        assert_eq!(
            Manifest::parse(&unknown).unwrap_err().0,
            "setting \"sign-in-button\": the button's command \"log-in\" isn't in [[commands]]"
        );
        let secret_default = ACCOUNT.replace(
            "key = \"token\"\ntype = \"secret\"",
            "key = \"token\"\ntype = \"secret\"\ndefault = \"x\"",
        );
        assert!(
            Manifest::parse(&secret_default)
                .unwrap_err()
                .0
                .contains("a secret has no default")
        );
        let unknown_type = ACCOUNT.replace("type = \"section\"", "type = \"heading\"");
        assert!(
            Manifest::parse(&unknown_type)
                .unwrap_err()
                .0
                .contains("secret, button, status, section")
        );
    }

    #[test]
    fn checks_a_value_the_way_settings_does() {
        let manifest = Manifest::parse(ACCOUNT).unwrap();
        let minutes = manifest.setting("minutes").unwrap();
        assert!(minutes.check_value(&Value::from(60)).is_ok());
        assert_eq!(
            minutes.check_value(&Value::from(61)).unwrap_err(),
            "it must be a whole number from 0 to 60"
        );
        assert!(minutes.check_value(&Value::from("5")).is_err());
        let todo = Manifest::parse(TODO).unwrap();
        let scope = todo.setting("scope").unwrap();
        assert!(scope.check_value(&Value::from("file")).is_ok());
        assert_eq!(
            scope.check_value(&Value::from("folder")).unwrap_err(),
            "it must be one of \"project\", \"file\""
        );
        let patterns = todo.setting("patterns").unwrap();
        assert!(patterns.check_value(&serde_json::json!(["a", "b"])).is_ok());
        assert!(patterns.check_value(&serde_json::json!(["a", 1])).is_err());
        let token = manifest.setting("token").unwrap();
        assert_eq!(
            token.check_value(&Value::from("x")).unwrap_err(),
            "it has no value"
        );
    }

    /// Text and records (API 0.3), in the array-of-tables form a plugin's own actions take.
    const ACTIONS: &str = r#"
id = "test.actions"
name = "Actions"
version = "0.1.0"
api = "0.3"

[[settings]]
key = "template"
type = "text"
title = "Template"
default = """
Line one
Line two"""

[[settings]]
key = "actions"
type = "records"
title = "Actions"

[[settings.fields]]
key = "name"
title = "Name"
type = "string"

[[settings.fields]]
key = "prompt"
title = "Prompt"
type = "text"

[[settings.fields]]
key = "mode"
title = "Mode"
type = "choice"
default = "default"
options = [{ value = "default", title = "Default" }, { value = "plan", title = "Plan" }]

[[settings.fields]]
key = "favorite"
title = "On the board"
type = "bool"

[[settings.default]]
name = "Take to Work"
prompt = """
Take {key} to work."""
favorite = true

[[settings.default]]
name = "Plan"
mode = "plan"

[[settings]]
key = "after"
type = "bool"
title = "After"
"#;

    #[test]
    fn reads_text_and_records() {
        let manifest = Manifest::parse(ACTIONS).unwrap();
        let template = manifest.setting("template").unwrap();
        assert_eq!(template.kind, SettingKind::Text);
        assert_eq!(template.default, Value::from("Line one\nLine two"));
        assert!(template.kind.has_value());
        let actions = manifest.setting("actions").unwrap();
        let SettingKind::Records(fields) = &actions.kind else {
            panic!("not records: {:?}", actions.kind);
        };
        let kinds: Vec<(&str, &RecordFieldKind, &Value)> = fields
            .iter()
            .map(|field| (field.key.as_str(), &field.kind, &field.default))
            .collect();
        assert_eq!(
            kinds[0],
            ("name", &RecordFieldKind::String, &Value::from(""))
        );
        assert_eq!(
            kinds[1],
            ("prompt", &RecordFieldKind::Text, &Value::from(""))
        );
        assert_eq!(kinds[2].0, "mode");
        assert_eq!(kinds[2].2, &Value::from("default"));
        assert_eq!(
            kinds[3],
            ("favorite", &RecordFieldKind::Bool, &Value::Bool(false))
        );
        assert_eq!(
            actions.default,
            serde_json::json!([
                {"name": "Take to Work", "prompt": "Take {key} to work.", "favorite": true},
                {"name": "Plan", "mode": "plan"},
            ])
        );
        assert!(actions.kind.has_value());
        // The table after the records' own tables is a setting of its own.
        assert_eq!(manifest.setting("after").unwrap().kind, SettingKind::Bool);
    }

    #[test]
    fn checks_text_and_records_values() {
        let manifest = Manifest::parse(ACTIONS).unwrap();
        let template = manifest.setting("template").unwrap();
        assert!(template.check_value(&Value::from("a\nb")).is_ok());
        assert_eq!(
            template.check_value(&Value::from(1)).unwrap_err(),
            "it must be a string"
        );
        let actions = manifest.setting("actions").unwrap();
        // Missing keys are fine: the field's default.
        assert!(
            actions
                .check_value(&serde_json::json!([{"name": "Review"}, {}]))
                .is_ok()
        );
        assert!(actions.check_value(&serde_json::json!([])).is_ok());
        let fields = "it must be a list of records with the fields \"name\", \"prompt\", \
                      \"mode\", \"favorite\"";
        for wrong in [
            serde_json::json!({"name": "x"}),
            serde_json::json!([{"title": "x"}]),
            serde_json::json!([{"favorite": "yes"}]),
            serde_json::json!([{"mode": "fast"}]),
            serde_json::json!(["x"]),
        ] {
            assert_eq!(actions.check_value(&wrong).unwrap_err(), fields, "{wrong}");
        }
    }

    #[test]
    fn rejects_mistakes_in_text_and_records() {
        let error = |text: &str| Manifest::parse(text).unwrap_err().0;
        let not_a_string =
            ACTIONS.replace("default = \"\"\"\nLine one\nLine two\"\"\"", "default = 1");
        assert_eq!(
            error(&not_a_string),
            "setting \"template\": the default must be a string"
        );
        let no_fields = r#"
id = "test.actions"
name = "Actions"
version = "0.1.0"
api = "0.3"

[[settings]]
key = "actions"
type = "records"
title = "Actions"
"#;
        assert_eq!(error(no_fields), "setting \"actions\": records need fields");
        let twice = ACTIONS.replacen("key = \"prompt\"", "key = \"name\"", 1);
        assert_eq!(
            error(&twice),
            "setting \"actions\": the field \"name\" is there twice"
        );
        let wrong_default = ACTIONS.replace("favorite = true", "favorite = \"yes\"");
        assert_eq!(
            error(&wrong_default),
            "setting \"actions\": the default must be a list of records of the fields"
        );
        let unknown_type = ACTIONS.replace(
            "type = \"bool\"\n\n[[settings.default]]",
            "type = \"number\"\n\n[[settings.default]]",
        );
        assert_eq!(
            error(&unknown_type),
            "setting \"actions\", field \"favorite\": unknown type \"number\" (string, text, \
             bool, choice, agent)"
        );
        let no_options = ACTIONS.replace(
            "options = [{ value = \"default\", title = \"Default\" }, { value = \"plan\", title = \
             \"Plan\" }]\n",
            "",
        );
        assert_eq!(
            error(&no_options),
            "setting \"actions\", field \"mode\": a choice needs options"
        );
        let field_default = ACTIONS.replace("default = \"default\"", "default = \"fast\"");
        assert_eq!(
            error(&field_default),
            "setting \"actions\", field \"mode\": the default doesn't fit the type"
        );
    }
}
