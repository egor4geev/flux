//! A language's, a server's and a debug adapter's configuration out of a plugin: queries, grammar,
//! install.

use std::borrow::Cow;
use std::sync::Arc;

use flux_dap::{AdapterOrigin, DebugAdapter, StartKind};
use flux_lsp::config::{Install, ServerConfig};
use flux_plugin::manifest::{
    DebugAdapterSpec, GrammarSourceSpec, InstallSpec, LanguageServerSpec, LanguageSpec,
    QueryPrecedence,
};
use flux_plugin::registry::PluginEntry;
use flux_syntax::{GrammarSource, LanguageConfig, Precedence, WasmModule};

/// Query files of a plugin's language, read and joined in order.
fn read_queries(
    entry: &PluginEntry,
    language: &LanguageSpec,
    files: &[String],
) -> Result<String, String> {
    let mut queries = Vec::new();
    for file in files {
        let bytes = entry
            .files
            .read(file)
            .ok_or_else(|| format!("{}: {file} is missing", language.id))?;
        let text = String::from_utf8(bytes.into_owned())
            .map_err(|_| format!("{}: {file} is not UTF-8", language.id))?;
        queries.push(text);
    }
    Ok(queries.join("\n"))
}

/// A plugin's language, resolved: the query files read and joined (highlights; with API 0.4 the
/// injections too), the grammar's bytes read.
pub(in crate::model::contributions) fn language_config(
    entry: &PluginEntry,
    language: &LanguageSpec,
) -> Result<LanguageConfig, String> {
    let highlights = read_queries(entry, language, &language.highlights)?;
    let injections = read_queries(entry, language, &language.injections)?;
    let grammar = entry
        .manifest
        .grammar(&language.grammar)
        .ok_or_else(|| format!("{}: no grammar {}", language.id, language.grammar))?;
    let grammar = match &grammar.source {
        GrammarSourceSpec::Builtin(name) => {
            if !flux_syntax::builtin_grammar_names().contains(&name.as_str()) {
                return Err(format!("{}: Flux has no grammar \"{name}\"", language.id));
            }
            GrammarSource::Builtin(name.clone())
        }
        GrammarSourceSpec::Wasm { path, symbol } => {
            let bytes = entry
                .files
                .read(path)
                .ok_or_else(|| format!("{}: {path} is missing", language.id))?;
            // A file on disk is read again when the grammar compiles, not kept (1–2 MB a grammar).
            let module = match (entry.files.path(path), bytes) {
                (Some(file), bytes) => WasmModule::file(file, &bytes),
                (None, Cow::Borrowed(bytes)) => WasmModule::Static(bytes),
                (None, Cow::Owned(bytes)) => WasmModule::Bytes(Arc::from(bytes)),
            };
            GrammarSource::Wasm {
                name: symbol.clone(),
                module,
            }
        }
    };
    Ok(LanguageConfig {
        name: language.id.clone(),
        display_name: entry
            .translate(crate::i18n::lang_code(), &language.name)
            .to_string(),
        extensions: language.extensions.clone(),
        file_names: language.file_names.clone(),
        file_patterns: language.file_patterns.clone(),
        aliases: language.aliases.clone(),
        grammar,
        highlights,
        injections,
        precedence: match language.precedence {
            QueryPrecedence::LastPattern => Precedence::LastPattern,
            QueryPrecedence::FirstPattern => Precedence::FirstPattern,
        },
    })
}

/// A plugin's language server as the window's language servers take it: the files it serves are
/// its own `extensions` and `file-names`, otherwise those of its languages.
pub(in crate::model::contributions) fn server_config(
    server: &LanguageServerSpec,
    languages: &[&LanguageSpec],
) -> ServerConfig {
    let (extensions, file_names, file_patterns) =
        if server.extensions.is_empty() && server.file_names.is_empty() {
            let served = languages
                .iter()
                .filter(|language| server.languages.contains(&language.id));
            let mut extensions = Vec::new();
            let mut file_names = Vec::new();
            let mut file_patterns = Vec::new();
            for language in served {
                extensions.extend(language.extensions.iter().cloned());
                file_names.extend(language.file_names.iter().cloned());
                // A language matched by its file name's pattern alone (`*.component.html`) is served
                // too (API 0.4).
                file_patterns.extend(language.file_patterns.iter().cloned());
            }
            (extensions, file_names, file_patterns)
        } else {
            (
                server.extensions.clone(),
                server.file_names.clone(),
                Vec::new(),
            )
        };
    ServerConfig {
        name: server.id.clone(),
        command: server.command.clone(),
        args: server.args.clone(),
        extensions,
        file_names,
        file_patterns,
        initialization_options: server.initialization_options.clone(),
        settings: server.settings.clone(),
        install: server.install.as_ref().map(install),
        // The user's own (`lsp.<server>.env`, part 10.5) come with `lsp::settings`.
        env: Default::default(),
        secondary: server.secondary,
        activation: server
            .activation
            .as_ref()
            .map(|activation| flux_lsp::Activation {
                files: activation.files.clone(),
                dependencies: activation.dependencies.clone(),
            }),
    }
}

/// A plugin's debug adapter: its files with breakpoints are its own `extensions`, otherwise those of
/// its languages.
pub(in crate::model::contributions) fn debug_adapter(
    entry: &PluginEntry,
    adapter: &DebugAdapterSpec,
    languages: &[&LanguageSpec],
) -> DebugAdapter {
    let extensions = match adapter.extensions.is_empty() {
        true => (languages.iter())
            .filter(|language| adapter.languages.contains(&language.id))
            .flat_map(|language| language.extensions.iter().cloned())
            .collect(),
        false => adapter.extensions.clone(),
    };
    DebugAdapter {
        id: adapter.id.clone(),
        name: entry
            .translate(crate::i18n::lang_code(), &adapter.name)
            .to_string(),
        languages: adapter.languages.clone(),
        programs: adapter.programs.clone(),
        extensions,
        command: adapter.command.clone(),
        args: adapter.args.clone(),
        env: adapter.env.clone(),
        install: adapter.install.as_ref().map(install),
        start: match adapter.attach {
            true => StartKind::Attach,
            false => StartKind::Launch,
        },
        arguments: adapter.arguments.clone().unwrap_or_default(),
        origin: AdapterOrigin::Plugin(entry.id().to_string()),
    }
}

pub(in crate::model::contributions) fn install(spec: &InstallSpec) -> Install {
    match spec {
        InstallSpec::Npm { packages, bin } => Install::Npm {
            packages: packages.clone(),
            bin: bin.clone(),
        },
        InstallSpec::GitHub { repo, asset, bin } => Install::GitHubRelease {
            repo: repo.clone(),
            asset: asset.clone(),
            bin: bin.clone(),
        },
        InstallSpec::GitHubArchive {
            repo,
            assets,
            entry,
        } => Install::GitHubArchive {
            repo: repo.clone(),
            assets: assets.clone(),
            entry: entry.clone(),
        },
        InstallSpec::PyPi { package, entry } => Install::PyPi {
            package: package.clone(),
            entry: entry.clone(),
        },
        InstallSpec::Go { package, bin } => Install::GoInstall {
            package: package.clone(),
            bin: bin.clone(),
        },
        InstallSpec::Rustup {
            component,
            fallback,
        } => Install::Rustup {
            component: component.clone(),
            fallback: Box::new(install(fallback)),
        },
    }
}
