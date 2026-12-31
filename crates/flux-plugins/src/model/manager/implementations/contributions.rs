use crate::base::icon_themes::IconThemeInfo;
use crate::base::theme::ThemeInfo;
use crate::i18n::{tr, trf};
use crate::model::manager::Shown;
use flux_dap::AdapterRegistry;
use flux_plugin::manifest::{
    DebugAdapterSpec, GrammarSourceSpec, InstallSpec, LanguageSpec, Manifest,
};

/// Formats a language's files and grammar on the window thread.
pub(crate) fn language_label(
    manifest: &Manifest,
    language: &LanguageSpec,
    translate: &dyn Fn(&str) -> String,
) -> String {
    let mut files: Vec<String> = language
        .extensions
        .iter()
        .map(|extension| format!(".{extension}"))
        .collect();
    files.extend(language.file_names.iter().cloned());
    files.extend(language.file_patterns.iter().cloned());
    let grammar = match manifest
        .grammar(&language.grammar)
        .map(|grammar| &grammar.source)
    {
        Some(GrammarSourceSpec::Builtin(_)) => tr("grammar built into Flux"),
        Some(GrammarSourceSpec::Wasm { .. }) => tr("WebAssembly grammar"),
        None => "",
    };
    let mut text = translate(&language.name);
    if !files.is_empty() {
        text = format!("{text} · {}", files.join(", "));
    }
    if !grammar.is_empty() {
        text = format!("{text} · {grammar}");
    }
    text
}

/// Lists the plugin's themes and appearances on the window thread.
pub(crate) fn theme_names(plugin: &Shown, themes: Vec<ThemeInfo>) -> Vec<(String, String)> {
    themes
        .into_iter()
        .filter(|theme| {
            theme
                .plugin
                .as_ref()
                .is_some_and(|owner| owner.as_ref() == plugin.id.as_ref())
        })
        .map(|theme| {
            let appearance = match theme.appearance {
                crate::base::theme::Appearance::Light => "light",
                crate::base::theme::Appearance::Dark => "dark",
            };
            (theme.name.to_string(), appearance.to_string())
        })
        .collect()
}

/// Lists the plugin's icon themes on the window thread.
pub(crate) fn icon_theme_names(plugin: &Shown, icons: Vec<IconThemeInfo>) -> Vec<String> {
    icons
        .into_iter()
        .filter(|icons| icons.plugin == plugin.id)
        .map(|icons| icons.name.to_string())
        .collect()
}

/// A debug adapter: its name, `how` it gets here, and whose place it takes: a plugin calls its own by
/// any name.
pub(crate) fn debugger_label(
    adapter: &DebugAdapterSpec,
    translate: &dyn Fn(&str) -> String,
    how: &str,
) -> String {
    let label = format!("{} · {how}", translate(&adapter.name));
    match AdapterRegistry::is_own(&adapter.id) {
        true => trf("{0} · replaces Flux’s own {1}", &[&label, &adapter.id]),
        false => label,
    }
}

/// How Flux installs a language server or a debug adapter, in a few words.
pub(crate) fn install_label(install: &InstallSpec) -> String {
    match install {
        InstallSpec::Npm { packages, .. } => trf("installs with npm: {0}", &[&packages.join(", ")]),
        InstallSpec::GitHub { repo, .. } | InstallSpec::GitHubArchive { repo, .. } => {
            trf("installs from GitHub: {0}", &[repo])
        }
        InstallSpec::PyPi { package, .. } => trf("installs from PyPI: {0}", &[package]),
        InstallSpec::Go { package, .. } => trf("installs with go install: {0}", &[package]),
        InstallSpec::Rustup { component, .. } => trf("installs with rustup: {0}", &[component]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::manager::HELLO;

    #[test]
    fn language_and_server_labels_include_files_grammar_and_package() {
        let manifest = Manifest::parse(&format!(
            r#"{HELLO}
[[languages]]
id = "rust"
name = "Rust"
extensions = ["rs"]
grammar = "rust"
highlights = "queries/highlights.scm"
[[grammars]]
id = "rust"
wasm = "grammars/rust.wasm"
"#
        ))
        .unwrap();
        assert_eq!(
            language_label(&manifest, &manifest.languages[0], &str::to_owned),
            "Rust · .rs · WebAssembly grammar"
        );
        assert_eq!(
            install_label(&InstallSpec::Go {
                package: "example/gopls".into(),
                bin: "gopls".into()
            }),
            "installs with go install: example/gopls"
        );
    }

    #[test]
    fn a_debugger_says_whose_place_it_takes() {
        let label = |id: &str| {
            let adapter = format!(
                "\n[[debug-adapters]]\nid = \"{id}\"\nname = \"Mine\"\nprograms = [\"php\"]\n\
                 extensions = [\"php\"]\ncommand = \"php\"\n"
            );
            let hello = HELLO.replace("api = \"0.2\"", "api = \"0.13\"");
            let manifest = Manifest::parse(&format!("{hello}{adapter}")).unwrap();
            debugger_label(
                &manifest.debug_adapters[0],
                &str::to_owned,
                "uses the one on this Mac",
            )
        };
        assert_eq!(label("php"), "Mine · uses the one on this Mac");
        assert_eq!(
            label("debugpy"),
            "Mine · uses the one on this Mac · replaces Flux’s own debugpy"
        );
    }

    #[test]
    fn themes_and_icon_sets_belong_to_the_selected_plugin() {
        use crate::PluginStatus;
        use crate::model::manager::candidate;
        use flux_plugin::install::CandidateKind;
        use flux_plugin::log::PluginLog;

        let entry = candidate(HELLO, CandidateKind::Archive).entry;
        let plugin = Shown {
            id: entry.id().to_string().into(),
            entry: entry.into(),
            status: PluginStatus::Disabled,
            log: PluginLog::memory(),
        };
        let themes = [None, Some(plugin.id.clone())].map(|owner| ThemeInfo {
            name: "Night".into(),
            appearance: crate::base::theme::Appearance::Dark,
            plugin: owner,
        });
        let icons = ["another.plugin".into(), plugin.id.clone()].map(|owner| IconThemeInfo {
            name: "Outline".into(),
            plugin: owner,
        });
        assert_eq!(
            theme_names(&plugin, themes.into()),
            [("Night".into(), "dark".into())]
        );
        assert_eq!(icon_theme_names(&plugin, icons.into()), ["Outline"]);
    }
}
