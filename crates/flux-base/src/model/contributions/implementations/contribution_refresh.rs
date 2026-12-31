//! Reading what the plugins contribute again when they change, and resolving it.

use std::collections::HashSet;
use std::sync::Arc;

use flux_plugin::manifest::LanguageSpec;
use flux_plugin::registry::{PluginEntry, PluginSource};
use gpui::App;

use crate::model::contributions::{
    Contributions, Resolved, debug_adapter, language_config, server_config,
};
use crate::settings;

/// Puts the contributions of the turned-on plugins in place before the window opens: the plugins
/// are found as the store will find them (bundled, installed, under development).
pub fn init(bundled: &'static [flux_plugin::registry::Bundled], cx: &mut App) {
    cx.set_global(Contributions::default());
    let dev = settings::dev_plugins(cx);
    let scan = flux_plugin::registry::scan(bundled, &dev);
    let entries: Vec<Arc<PluginEntry>> = scan
        .plugins
        .into_iter()
        .filter(|entry| entry.problem.is_none() && settings::plugin_enabled(entry.id(), cx))
        .map(Arc::new)
        .collect();
    refresh(&entries, cx);
}

/// Puts the contributions of `plugins` (the turned-on ones, in the store's order) in place and
/// takes away those of the others. Returns the problems found now, by plugin id: the store writes
/// them into the plugins' logs.
pub fn refresh(plugins: &[Arc<PluginEntry>], cx: &mut App) -> Vec<(String, String)> {
    if !cx.has_global::<Contributions>() {
        cx.set_global(Contributions::default());
    }
    let unchanged = {
        let current = &cx.global::<Contributions>().plugins;
        current.len() == plugins.len()
            && current
                .iter()
                .zip(plugins)
                .all(|(a, b)| Arc::ptr_eq(a, b) || same_entry(a, b))
    };
    if unchanged {
        return Vec::new();
    }
    let Resolved {
        languages,
        servers,
        debug_adapters,
        server_plugins,
        lsp_ids,
        mut problems,
    } = resolve(plugins);

    // Languages: registered per plugin; the plugins that are gone take theirs away.
    let registered: HashSet<String> = cx
        .global::<Contributions>()
        .plugins
        .iter()
        .map(|entry| entry.id().to_string())
        .collect();
    let now: HashSet<String> = plugins.iter().map(|entry| entry.id().to_string()).collect();
    for gone in registered.difference(&now) {
        flux_syntax::unregister(gone);
    }
    for (owner, configs) in languages {
        flux_syntax::register(&owner, configs);
    }

    // Themes and icons.
    problems.extend(crate::theme::load_plugin_themes(plugins, cx));
    problems.extend(crate::icon_themes::load_plugin_icons(plugins, cx));

    let contributions = cx.global_mut::<Contributions>();
    contributions.plugins = plugins.to_vec();
    contributions.servers = servers;
    contributions.debug_adapters = debug_adapters;
    contributions.server_plugins = server_plugins;
    contributions.lsp_ids = lsp_ids;
    contributions.problems.clear();
    for (plugin, problem) in &problems {
        contributions
            .problems
            .entry(plugin.clone())
            .or_default()
            .push(problem.clone());
    }
    contributions.generation += 1;
    problems
}

/// Reads the languages, language servers and debug adapters of `plugins` (the turned-on ones, in
/// order).
pub fn resolve(plugins: &[Arc<PluginEntry>]) -> Resolved {
    let mut resolved = Resolved::default();
    for entry in plugins {
        let mut configs = Vec::new();
        for language in &entry.manifest.languages {
            match language_config(entry, language) {
                Ok(config) => configs.push(config),
                Err(problem) => resolved.problems.push((entry.id().to_string(), problem)),
            }
            resolved
                .lsp_ids
                .insert(language.id.clone(), language.lsp_id().to_string());
        }
        resolved.languages.push((entry.id().to_string(), configs));
    }
    // Language servers: the files of the languages they name, of any plugin. A server's name is
    // its key (its folder among installed servers): a later plugin with the same server replaces
    // the earlier one's config, in its place.
    let languages: Vec<&LanguageSpec> = plugins
        .iter()
        .flat_map(|entry| &entry.manifest.languages)
        .collect();
    for entry in plugins {
        for server in &entry.manifest.language_servers {
            let config = server_config(server, &languages);
            if config.extensions.is_empty() && config.file_names.is_empty() {
                resolved.problems.push((
                    entry.id().to_string(),
                    format!(
                        "{}: serves no files — none of its languages ({}) is installed",
                        server.id,
                        server.languages.join(", ")
                    ),
                ));
            }
            resolved
                .server_plugins
                .insert(config.name.clone(), entry.id().to_string());
            match resolved
                .servers
                .iter_mut()
                .find(|known| known.name == config.name)
            {
                Some(known) => *known = config,
                None => resolved.servers.push(config),
            }
        }
        for adapter in &entry.manifest.debug_adapters {
            let adapter = debug_adapter(entry, adapter, &languages);
            if adapter.extensions.is_empty() {
                resolved.problems.push((
                    entry.id().to_string(),
                    format!(
                        "{}: no files to set breakpoints in — none of its languages ({}) is installed",
                        adapter.id,
                        adapter.languages.join(", ")
                    ),
                ));
            }
            // Of two with one id the later plugin's counts, in the place of the first.
            match (resolved.debug_adapters.iter_mut()).find(|known| known.id == adapter.id) {
                Some(known) => *known = adapter,
                None => resolved.debug_adapters.push(adapter),
            }
        }
    }
    resolved
}

/// The same plugin as before: same source, manifest and files (a reload makes a new entry).
fn same_entry(a: &PluginEntry, b: &PluginEntry) -> bool {
    a.source == b.source
        && a.manifest == b.manifest
        && a.files.dir() == b.files.dir()
        && a.source != PluginSource::Dev
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::config::Install;
    use flux_plugin::manifest::Manifest;
    use flux_plugin::registry::{PluginFiles, PluginSource};
    use flux_syntax::GrammarSource;

    const MANIFEST: &str = r#"
id = "test.lang"
name = "Lang"
version = "1.0.0"
api = "0.2"

[[languages]]
id = "zzlang"
name = "ZZ Lang"
extensions = ["zz"]
grammar = "javascript"
highlights = ["queries/a.scm", "queries/b.scm"]
lsp-id = "zz"

[[grammars]]
id = "javascript"
builtin = "javascript"

[[language-servers]]
id = "zz-ls"
command = "zz-ls"
languages = ["zzlang"]
install = { npm = ["zz-ls"], bin = "zz-ls" }
"#;

    static FILES: &[(&str, &[u8])] = &[
        ("queries/a.scm", b"(string) @string"),
        ("queries/b.scm", b"(number) @number"),
    ];

    fn entry() -> PluginEntry {
        let manifest = Manifest::parse(MANIFEST).unwrap();
        PluginEntry {
            manifest,
            files: PluginFiles::Embedded(FILES),
            source: PluginSource::Bundled,
            locales: Default::default(),
            problem: None,
        }
    }

    #[test]
    fn a_language_reads_its_queries_and_grammar() {
        let entry = entry();
        let config = language_config(&entry, &entry.manifest.languages[0]).unwrap();
        assert_eq!(config.name, "zzlang");
        assert_eq!(config.highlights, "(string) @string\n(number) @number");
        assert_eq!(config.grammar, GrammarSource::Builtin("javascript".into()));
        let mut broken = entry.manifest.languages[0].clone();
        broken.highlights.push("queries/missing.scm".into());
        assert!(
            language_config(&entry, &broken)
                .unwrap_err()
                .contains("queries/missing.scm")
        );
    }

    #[test]
    fn an_api_04_language_reads_its_injections_and_patterns() {
        let manifest = MANIFEST.replace("api = \"0.2\"", "api = \"0.4\"").replace(
            "lsp-id = \"zz\"",
            "lsp-id = \"zz\"\ninjections = \"queries/b.scm\"\nfile-patterns = [\".zz.*\"]",
        );
        let entry = PluginEntry {
            manifest: Manifest::parse(&manifest).unwrap(),
            files: PluginFiles::Embedded(FILES),
            source: PluginSource::Bundled,
            locales: Default::default(),
            problem: None,
        };
        let config = language_config(&entry, &entry.manifest.languages[0]).unwrap();
        assert_eq!(config.injections, "(number) @number");
        assert_eq!(config.file_patterns, [".zz.*"]);
        // Without injections, none.
        let entry = self::entry();
        let config = language_config(&entry, &entry.manifest.languages[0]).unwrap();
        assert!(config.injections.is_empty());
    }

    #[test]
    fn a_server_serves_its_languages_files() {
        let entry = entry();
        let languages: Vec<&LanguageSpec> = entry.manifest.languages.iter().collect();
        let config = server_config(&entry.manifest.language_servers[0], &languages);
        assert_eq!(config.name, "zz-ls");
        assert_eq!(config.extensions, ["zz"]);
        assert_eq!(
            config.install,
            Some(Install::Npm {
                packages: vec!["zz-ls".into()],
                bin: "zz-ls".into()
            })
        );
    }

    /// A plugin of `manifest` with the query files of [`FILES`].
    fn plugin(manifest: &str, source: PluginSource) -> Arc<PluginEntry> {
        Arc::new(PluginEntry {
            manifest: Manifest::parse(manifest).unwrap(),
            files: PluginFiles::Embedded(FILES),
            source,
            locales: Default::default(),
            problem: None,
        })
    }

    #[test]
    fn debug_adapters_know_the_files_of_their_languages() {
        let debugs = |id: &str, name: &str, files: &str| {
            format!(
                "id = \"{id}\"\nname = \"Debug\"\nversion = \"1.0.0\"\napi = \"0.13\"\n\n\
                 [[debug-adapters]]\nid = \"zz\"\nname = \"{name}\"\nprograms = [\"zz\"]\n{files}\n\
                 command = \"zz-debug\"\nargs = [\"--port\", \"{{port}}\"]\nattach = true\n"
            )
        };
        let first = plugin(MANIFEST, PluginSource::Bundled);
        let second = debugs("test.debug", "ZZ", "languages = [\"zzlang\"]");
        let second = plugin(&second, PluginSource::Installed);
        let resolved = resolve(&[first.clone(), second.clone()]);
        let [adapter] = resolved.debug_adapters.as_slice() else {
            panic!("{:?}", resolved.debug_adapters);
        };
        assert_eq!((adapter.id.as_str(), adapter.name.as_str()), ("zz", "ZZ"));
        assert_eq!(adapter.extensions, ["zz"]);
        assert_eq!(adapter.start, flux_dap::StartKind::Attach);
        let from = flux_dap::AdapterOrigin::Plugin("test.debug".into());
        assert_eq!(adapter.origin, from);
        assert!(resolved.problems.is_empty(), "{:?}", resolved.problems);

        // A later plugin has its own one with that id, for files of its own.
        let third = debugs("test.third", "ZZ 2", "extensions = [\"zzz\"]");
        let third = plugin(&third, PluginSource::Installed);
        let resolved = resolve(&[first, second.clone(), third]);
        let names: Vec<&str> = (resolved.debug_adapters.iter())
            .map(|adapter| adapter.name.as_str())
            .collect();
        assert_eq!(names, ["ZZ 2"]);
        assert_eq!(resolved.debug_adapters[0].extensions, ["zzz"]);

        // Without the plugin of its language it says why there is no place for breakpoints.
        let alone = resolve(&[second]).problems;
        assert_eq!(alone.len(), 1);
        assert!(
            alone[0].1.contains("none of its languages (zzlang)"),
            "{alone:?}"
        );
    }

    #[test]
    fn plugins_resolve_into_languages_servers_and_owners() {
        // A second plugin brings its own zz-ls (a newer one): it replaces the first one's config,
        // in its place; another server serves files of the first plugin's language.
        let second = r#"
id = "test.more"
name = "More"
version = "1.0.0"
api = "0.2"

[[language-servers]]
id = "zz-ls"
command = "zz-ls-2"
languages = ["zzlang"]

[[language-servers]]
id = "zz-lint"
command = "zz-lint"
extensions = ["zz"]
"#;
        let plugins = [
            plugin(MANIFEST, PluginSource::Bundled),
            plugin(second, PluginSource::Installed),
        ];
        let resolved = resolve(&plugins);
        assert!(resolved.problems.is_empty(), "{:?}", resolved.problems);
        let owners: Vec<&str> = resolved.languages.iter().map(|(o, _)| o.as_str()).collect();
        assert_eq!(owners, ["test.lang", "test.more"]);
        assert_eq!(resolved.languages[0].1.len(), 1);
        assert!(resolved.languages[1].1.is_empty());
        let names: Vec<&str> = resolved.servers.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["zz-ls", "zz-lint"]);
        assert_eq!(resolved.servers[0].command, "zz-ls-2");
        assert_eq!(resolved.servers[0].extensions, ["zz"]);
        assert_eq!(resolved.server_plugins["zz-ls"], "test.more");
        assert_eq!(resolved.server_plugins["zz-lint"], "test.more");
        assert_eq!(resolved.lsp_ids["zzlang"], "zz");
    }

    #[test]
    fn what_cant_be_read_is_a_problem_of_its_plugin() {
        let broken = MANIFEST
            .replace("\"queries/b.scm\"", "\"queries/missing.scm\"")
            .replace("builtin = \"javascript\"", "builtin = \"cobol\"");
        let resolved = resolve(&[plugin(&broken, PluginSource::Bundled)]);
        assert_eq!(resolved.problems.len(), 1, "{:?}", resolved.problems);
        assert_eq!(resolved.problems[0].0, "test.lang");
        assert!(resolved.problems[0].1.contains("queries/missing.scm"));
        // The language is left out; its server serves no files.
        assert!(resolved.languages[0].1.is_empty());
        let unknown = MANIFEST.replace("builtin = \"javascript\"", "builtin = \"cobol\"");
        let resolved = resolve(&[plugin(&unknown, PluginSource::Bundled)]);
        assert!(
            resolved.problems[0].1.contains("cobol"),
            "{:?}",
            resolved.problems
        );
        let lonely = r#"
id = "test.lonely"
name = "Lonely"
version = "1.0.0"
api = "0.2"

[[language-servers]]
id = "lonely-ls"
command = "lonely-ls"
languages = ["nothing"]
"#;
        let resolved = resolve(&[plugin(lonely, PluginSource::Installed)]);
        assert_eq!(resolved.servers.len(), 1);
        assert!(resolved.problems[0].1.contains("serves no files"));
    }

    #[test]
    fn a_reloaded_plugin_under_development_is_not_the_same() {
        let bundled = plugin(MANIFEST, PluginSource::Bundled);
        let again = plugin(MANIFEST, PluginSource::Bundled);
        assert!(same_entry(&bundled, &again));
        let dev = plugin(MANIFEST, PluginSource::Dev);
        let reloaded = plugin(MANIFEST, PluginSource::Dev);
        assert!(!same_entry(&dev, &reloaded), "its files may have changed");
    }
}
