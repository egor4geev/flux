//! The languages, grammars and language servers of the manifest, checked and read.

use crate::api::{ActivationSpec, GrammarSourceSpec, LanguageServerSpec};
use crate::model::manifest::{
    GrammarSpec, LanguageSpec, ManifestError, OneOrMany, RawActivation, RawGrammar, RawInstall,
    RawLanguage, RawLanguageServer, api_at_least, check_relative, is_valid_language_id,
    toml_to_json, unique,
};

/// The languages, grammars and language servers of a manifest.
type LanguageParts = (Vec<LanguageSpec>, Vec<GrammarSpec>, Vec<LanguageServerSpec>);

/// A pattern of file names (`file-patterns`): not empty, no folders, every `[` closed. Flux
/// matches it with `flux_syntax::glob_matches`, which takes the same patterns.
fn check_file_pattern(language: &str, pattern: &str) -> Result<(), ManifestError> {
    let error = |why: &str| {
        Err(ManifestError(format!(
            "language \"{language}\": file pattern \"{pattern}\" — {why}"
        )))
    };
    if pattern.is_empty() {
        return error("it is empty");
    }
    if pattern.contains(['/', '\\']) {
        return error("a pattern of a file name, without folders");
    }
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '[' {
            i += 1;
            continue;
        }
        // A `]` right after `[` or `[!` is a member of the set, not its end.
        let mut end = i + 1;
        if matches!(chars.get(end), Some('!' | '^')) {
            end += 1;
        }
        if chars.get(end) == Some(&']') {
            end += 1;
        }
        match chars[end.min(chars.len())..].iter().position(|&c| c == ']') {
            Some(offset) => i = end + offset + 1,
            None => return error("a `[` without its `]`"),
        }
    }
    Ok(())
}

/// Checks the languages, grammars and servers of a manifest: ids, references between them, paths.
pub(in crate::model::manifest) fn check_languages(
    api: &str,
    raw_languages: Vec<RawLanguage>,
    raw_grammars: Vec<RawGrammar>,
    raw_servers: Vec<RawLanguageServer>,
) -> Result<LanguageParts, ManifestError> {
    let error = |message: String| Err(ManifestError(message));
    unique("grammar", raw_grammars.iter().map(|g| g.id.as_str()))?;
    let mut grammars = Vec::new();
    for raw in raw_grammars {
        let source = match (raw.wasm, raw.builtin) {
            (Some(path), None) => {
                check_relative(&format!("grammar \"{}\"", raw.id), &path)?;
                let symbol = raw.symbol.unwrap_or_else(|| raw.id.replace('-', "_"));
                GrammarSourceSpec::Wasm { path, symbol }
            }
            (None, Some(name)) if raw.symbol.is_none() => GrammarSourceSpec::Builtin(name),
            _ => {
                return error(format!(
                    "grammar \"{}\": either `wasm` (with an optional `symbol`) or `builtin`",
                    raw.id
                ));
            }
        };
        grammars.push(GrammarSpec { id: raw.id, source });
    }
    unique("language", raw_languages.iter().map(|l| l.id.as_str()))?;
    let mut languages = Vec::new();
    for raw in raw_languages {
        if !is_valid_language_id(&raw.id) {
            return error(format!(
                "language \"{}\": lowercase letters, digits, \"-\", \"_\", \"+\", \"#\"",
                raw.id
            ));
        }
        if raw.name.trim().is_empty() {
            return error(format!("language \"{}\": the name is empty", raw.id));
        }
        if !grammars.iter().any(|grammar| grammar.id == raw.grammar) {
            return error(format!(
                "language \"{}\": the grammar \"{}\" isn't in [[grammars]]",
                raw.id, raw.grammar
            ));
        }
        let highlights = raw.highlights.into_vec();
        if highlights.is_empty() {
            return error(format!("language \"{}\": no highlights", raw.id));
        }
        for file in &highlights {
            check_relative(&format!("language \"{}\"", raw.id), file)?;
        }
        if let Some(icon) = &raw.icon {
            check_relative(&format!("language \"{}\"", raw.id), icon)?;
        }
        // The keys of API 0.4: to an older Flux they are unknown, so an older manifest can't have
        // them.
        for (key, used) in [
            ("injections", raw.injections.is_some()),
            ("file-patterns", raw.file_patterns.is_some()),
        ] {
            if used && !api_at_least(api, 0, 4) {
                return error(format!(
                    "language \"{}\": unknown field `{key}` (it needs api = \"0.4\")",
                    raw.id
                ));
            }
        }
        let injections = raw.injections.map(OneOrMany::into_vec).unwrap_or_default();
        for file in &injections {
            check_relative(&format!("language \"{}\"", raw.id), file)?;
        }
        let file_patterns = raw.file_patterns.unwrap_or_default();
        for pattern in &file_patterns {
            check_file_pattern(&raw.id, pattern)?;
        }
        if raw
            .extensions
            .iter()
            .any(|extension| extension.starts_with('.'))
        {
            return error(format!(
                "language \"{}\": extensions go without the dot (\"rs\", not \".rs\")",
                raw.id
            ));
        }
        languages.push(LanguageSpec {
            id: raw.id,
            name: raw.name,
            extensions: raw
                .extensions
                .into_iter()
                .map(|extension| extension.to_ascii_lowercase())
                .collect(),
            file_names: raw.file_names,
            file_patterns,
            aliases: raw.aliases,
            grammar: raw.grammar,
            highlights,
            injections,
            precedence: raw.precedence,
            lsp_id: raw.lsp_id,
            icon: raw.icon,
            icon_color: raw.icon_color,
        });
    }
    unique("language server", raw_servers.iter().map(|s| s.id.as_str()))?;
    let mut servers = Vec::new();
    for raw in raw_servers {
        if raw.command.trim().is_empty() {
            return error(format!("language server \"{}\": no command", raw.id));
        }
        if raw.languages.is_empty() && raw.extensions.is_empty() && raw.file_names.is_empty() {
            return error(format!(
                "language server \"{}\": which files — `languages`, `extensions` or `file-names`",
                raw.id
            ));
        }
        for (key, used) in [
            ("secondary", raw.secondary.is_some()),
            ("activation", raw.activation.is_some()),
        ] {
            if used && !api_at_least(api, 0, 4) {
                return error(format!(
                    "language server \"{}\": unknown field `{key}` (it needs api = \"0.4\")",
                    raw.id
                ));
            }
        }
        let activation = match raw.activation {
            Some(activation) => Some(check_activation(&raw.id, activation)?),
            None => None,
        };
        servers.push(LanguageServerSpec {
            id: raw.id,
            command: raw.command,
            args: raw.args,
            languages: raw.languages,
            extensions: raw
                .extensions
                .into_iter()
                .map(|extension| extension.to_ascii_lowercase())
                .collect(),
            file_names: raw.file_names,
            initialization_options: raw.initialization_options.map(toml_to_json),
            settings: raw.settings.map(toml_to_json),
            install: raw.install.map(RawInstall::check),
            secondary: raw.secondary.unwrap_or(false),
            activation,
        });
    }
    Ok((languages, grammars, servers))
}

/// A server's `activation`: something to look for, patterns of file names without folders or
/// braces (`{a,b}` isn't a pattern: the variants are listed), package names.
fn check_activation(server: &str, raw: RawActivation) -> Result<ActivationSpec, ManifestError> {
    let error = |why: String| {
        Err(ManifestError(format!(
            "language server \"{server}\": activation — {why}"
        )))
    };
    if raw.files.is_empty() && raw.dependencies.is_empty() {
        return error("`files` or `dependencies`".into());
    }
    for pattern in &raw.files {
        if pattern.contains(['{', '}']) {
            return error(format!(
                "\"{pattern}\": no braces, list the variants (\"a.js\", \"a.ts\") or use `*`"
            ));
        }
        if let Err(why) = flux_platform::glob::check_glob(pattern) {
            return error(why);
        }
    }
    for name in &raw.dependencies {
        let parts: Vec<&str> = name.split('/').collect();
        let fine = !name.trim().is_empty()
            && parts.len() <= 2
            && parts
                .iter()
                .all(|part| flux_platform::glob::check_glob(part).is_ok());
        if !fine {
            return error(format!(
                "\"{name}\" isn't a package name (\"eslint\", \"@tailwindcss/*\")"
            ));
        }
    }
    Ok(ActivationSpec {
        files: raw.files,
        dependencies: raw.dependencies,
    })
}
