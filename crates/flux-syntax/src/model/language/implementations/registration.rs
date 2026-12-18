use std::path::Path;
use std::sync::{Arc, RwLock};

use flux_platform::glob::glob_matches;

use crate::LanguageConfig;
use crate::model::language::{Language, Registry};

static REGISTRY: RwLock<Registry> = RwLock::new(Registry {
    owners: Vec::new(),
    generation: 0,
});

/// Registers the languages of `owner` (a plugin id), replacing what it registered before. A
/// language whose config is unchanged keeps its loaded grammar and compiled query. An empty list
/// is the same as [`unregister`]. Returns whether anything changed ([`generation`] bumps then).
pub fn register(owner: &str, configs: Vec<LanguageConfig>) -> bool {
    let mut registry = REGISTRY.write().unwrap();
    let previous = registry.owners.iter().position(|(known, _)| known == owner);
    if configs.is_empty() {
        let Some(index) = previous else {
            return false;
        };
        registry.owners.remove(index);
        registry.generation += 1;
        return true;
    }
    let old = previous.map(|index| std::mem::take(&mut registry.owners[index].1));
    let unchanged = old
        .as_ref()
        .is_some_and(|old| old.iter().map(|l| &l.config).eq(configs.iter()));
    let languages = configs
        .into_iter()
        .map(|config| {
            old.iter()
                .flatten()
                .find(|language| language.config == config)
                .cloned()
                .unwrap_or_else(|| Arc::new(Language::new(owner, config)))
        })
        .collect();
    match previous {
        Some(index) => registry.owners[index].1 = languages,
        None => registry.owners.push((owner.to_string(), languages)),
    }
    if !unchanged {
        registry.generation += 1;
    }
    !unchanged
}

/// Removes the languages of `owner`.
pub fn unregister(owner: &str) {
    register(owner, Vec::new());
}

/// Bumps every time the registered languages change: documents look their language up again.
pub fn generation() -> u64 {
    REGISTRY.read().unwrap().generation
}

/// All registered languages, in registration order.
pub fn languages() -> Vec<Arc<Language>> {
    let registry = REGISTRY.read().unwrap();
    registry
        .owners
        .iter()
        .flat_map(|(_, languages)| languages.iter().cloned())
        .collect()
}

/// The language by its name or one of its aliases, in any case. A later registration wins.
pub fn language_by_name(name: &str) -> Option<Arc<Language>> {
    let registry = REGISTRY.read().unwrap();
    let all = registry.owners.iter().flat_map(|(_, languages)| languages);
    let found: Vec<&Arc<Language>> = all
        .filter(|language| {
            language.config.name.eq_ignore_ascii_case(name)
                || language
                    .config
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(name))
        })
        .collect();
    found.last().map(|language| (*language).clone())
}

/// The language of a file: by its exact name (`Cargo.lock`, `.zshrc`), otherwise by a pattern of
/// names (`.env.*`; the longest matching pattern wins), otherwise by its extension (in any case). A
/// later registration wins: a plugin installed over a bundled one takes its files.
pub fn language_for_path(path: &Path) -> Option<Arc<Language>> {
    let file_name = path.file_name()?.to_str()?;
    let registry = REGISTRY.read().unwrap();
    let all: Vec<&Arc<Language>> = registry
        .owners
        .iter()
        .flat_map(|(_, languages)| languages)
        .collect();
    if let Some(language) = all
        .iter()
        .rev()
        .find(|language| language.config.file_names.iter().any(|n| n == file_name))
    {
        return Some((*language).clone());
    }
    // The longest pattern is the most specific: `*.component.html` over `*.html`-like ones. On a
    // tie, the later registration (the first one met going back).
    let mut best: Option<(usize, &Arc<Language>)> = None;
    for language in all.iter().rev() {
        for pattern in &language.config.file_patterns {
            let length = pattern.chars().count();
            if best.is_none_or(|(longest, _)| length > longest) && glob_matches(pattern, file_name)
            {
                best = Some((length, language));
            }
        }
    }
    if let Some((_, language)) = best {
        return Some(language.clone());
    }
    let extension = path.extension()?.to_str()?;
    all.iter()
        .rev()
        .find(|language| {
            language
                .config
                .extensions
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
        .map(|language| (*language).clone())
}

/// The language an injection names (`#set! injection.language "ts"`, a Markdown fence's `py`), in
/// any case: by id first, then by alias, then by extension. A later registration wins within each.
pub fn injected_language(name: &str) -> Option<Arc<Language>> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let registry = REGISTRY.read().unwrap();
    let all: Vec<&Arc<Language>> = registry
        .owners
        .iter()
        .flat_map(|(_, languages)| languages)
        .collect();
    let by = |names: fn(&LanguageConfig) -> &[String]| {
        all.iter()
            .rev()
            .find(|language| {
                names(&language.config)
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(name))
            })
            .map(|language| (*language).clone())
    };
    by(|config| std::slice::from_ref(&config.name))
        .or_else(|| by(|config| &config.aliases))
        .or_else(|| by(|config| &config.extensions))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Precedence;
    use crate::model::language::GrammarSource;
    use crate::standard;

    fn name_for(path: &str) -> Option<String> {
        standard::register();
        language_for_path(Path::new(path)).map(|language| language.name().to_string())
    }

    #[test]
    fn detects_language_by_extension_and_file_name() {
        let name = |path: &str| name_for(path);
        assert_eq!(name("src/main.rs").as_deref(), Some("rust"));
        assert_eq!(name("/abs/path/LIB.RS").as_deref(), Some("rust"));
        assert_eq!(name("Cargo.toml").as_deref(), Some("toml"));
        assert_eq!(name("Cargo.lock").as_deref(), Some("toml"));
        assert_eq!(name("package.json").as_deref(), Some("json"));
        assert_eq!(name(".vscode/settings.jsonc").as_deref(), Some("json"));
        assert_eq!(name("README.md").as_deref(), Some("markdown"));
        assert_eq!(name("ci.yml").as_deref(), Some("yaml"));
        assert_eq!(name("ci.yaml").as_deref(), Some("yaml"));
        assert_eq!(name("/home/me/.bashrc").as_deref(), Some("bash"));
        assert_eq!(name(".zshrc").as_deref(), Some("bash"));
        assert_eq!(name("build.sh").as_deref(), Some("bash"));
        assert_eq!(name("setup.py").as_deref(), Some("python"));
        assert_eq!(name("stubs.pyi").as_deref(), Some("python"));
        assert_eq!(name("main.go").as_deref(), Some("go"));
        assert_eq!(name("index.js").as_deref(), Some("javascript"));
        assert_eq!(name("index.mjs").as_deref(), Some("javascript"));
        assert_eq!(name("index.cjs").as_deref(), Some("javascript"));
        assert_eq!(name("App.jsx").as_deref(), Some("javascript"));
        assert_eq!(name("index.ts").as_deref(), Some("typescript"));
        assert_eq!(name("index.d.mts").as_deref(), Some("typescript"));
        assert_eq!(name("App.tsx").as_deref(), Some("tsx"));
    }

    #[test]
    fn unknown_files_have_no_language() {
        assert_eq!(name_for("Makefile"), None);
        assert_eq!(name_for("notes.txt"), None);
        assert_eq!(name_for("no_extension"), None);
        assert_eq!(name_for(".gitignore"), None);
        assert_eq!(name_for(""), None);
        assert_eq!(name_for("/"), None);
    }

    #[test]
    fn finds_language_by_name_and_alias() {
        standard::register();
        assert_eq!(
            language_by_name("tsx").map(|l| l.name().to_string()),
            Some("tsx".into())
        );
        assert_eq!(
            language_by_name("RS").map(|l| l.name().to_string()),
            Some("rust".into())
        );
        assert!(language_by_name("cobol").is_none());
        // Other tests register and remove languages of their own meanwhile.
        for language in languages()
            .into_iter()
            .filter(|language| language.owner() == standard::OWNER)
        {
            assert_eq!(language_by_name(language.name()).as_ref(), Some(&language));
        }
    }

    fn config(name: &str, extension: &str) -> LanguageConfig {
        LanguageConfig {
            name: name.into(),
            display_name: name.to_uppercase(),
            extensions: vec![extension.into()],
            file_names: Vec::new(),
            file_patterns: Vec::new(),
            aliases: Vec::new(),
            grammar: GrammarSource::Builtin("json".into()),
            highlights: "(string) @string".into(),
            injections: String::new(),
            precedence: Precedence::LastPattern,
        }
    }

    #[test]
    fn registering_replaces_an_owners_languages_and_keeps_unchanged_ones() {
        register(
            "test.replace",
            vec![config("zzreplace-a", "zza"), config("zzreplace-b", "zzb")],
        );
        let a = language_by_name("zzreplace-a").unwrap();
        let before = generation();
        assert!(register("test.replace", vec![config("zzreplace-a", "zza")]));
        assert!(generation() > before);
        assert!(Arc::ptr_eq(&language_by_name("zzreplace-a").unwrap(), &a));
        assert!(language_by_name("zzreplace-b").is_none());
        // Other tests register languages meanwhile: the global generation is theirs too.
        assert!(
            !register("test.replace", vec![config("zzreplace-a", "zza")]),
            "nothing changed"
        );
        unregister("test.replace");
        assert!(language_by_name("zzreplace-a").is_none());
    }

    #[test]
    fn a_later_owner_takes_the_files() {
        register("test.first", vec![config("zzfirst", "zzx")]);
        register("test.second", vec![config("zzsecond", "zzx")]);
        let found = language_for_path(Path::new("a.ZZX")).unwrap();
        assert_eq!(found.name(), "zzsecond");
        assert_eq!(found.owner(), "test.second");
        unregister("test.second");
        assert_eq!(
            language_for_path(Path::new("a.zzx")).unwrap().name(),
            "zzfirst"
        );
        unregister("test.first");
    }

    #[test]
    fn file_names_win_over_patterns_and_the_longest_pattern_wins() {
        let mut env = config("zzenv", "zzenv");
        env.file_patterns = vec![".zzenv.*".into(), "*.zzenv".into()];
        let mut html = config("zzhtml", "zzhtml");
        html.file_names = vec!["exact.component.zzhtml".into()];
        let mut angular = config("zzangular", "zzangular");
        angular.file_patterns = vec!["*.component.zzhtml".into(), "*.zzhtml".into()];
        register("test.patterns", vec![env, html, angular]);
        let name = |path: &str| language_for_path(Path::new(path)).map(|l| l.name().to_string());
        assert_eq!(name("/p/.zzenv.local").as_deref(), Some("zzenv"));
        assert_eq!(name("/p/prod.ZZENV").as_deref(), Some("zzenv"));
        assert_eq!(
            name("/p/app.component.zzhtml").as_deref(),
            Some("zzangular")
        );
        // A pattern wins over the extension of another language.
        assert_eq!(name("/p/page.zzhtml").as_deref(), Some("zzangular"));
        assert_eq!(name("/p/exact.component.zzhtml").as_deref(), Some("zzhtml"));
        // Another plugin's longer pattern wins over a shorter one registered later.
        let mut short = config("zzshort", "zzshort");
        short.file_patterns = vec!["*.zzhtml".into()];
        register("test.patterns-later", vec![short]);
        assert_eq!(
            name("/p/app.component.zzhtml").as_deref(),
            Some("zzangular")
        );
        assert_eq!(
            name("/p/page.zzhtml").as_deref(),
            Some("zzshort"),
            "a tie: the later one"
        );
        unregister("test.patterns-later");
        unregister("test.patterns");
    }

    #[test]
    fn an_injected_language_goes_by_id_then_alias_then_extension() {
        let mut first = config("zzinj-a", "zzinj-ext");
        first.aliases = vec!["zzinj-b".into()];
        let second = config("zzinj-b", "zzinj-other");
        register("test.injected", vec![first, second]);
        let name = |n: &str| injected_language(n).map(|l| l.name().to_string());
        assert_eq!(name("ZZINJ-A").as_deref(), Some("zzinj-a"));
        assert_eq!(
            name("zzinj-b").as_deref(),
            Some("zzinj-b"),
            "an id before an alias"
        );
        assert_eq!(
            name(" zzinj-ext ").as_deref(),
            Some("zzinj-a"),
            "an extension"
        );
        assert_eq!(name("zzinj-none"), None);
        assert_eq!(name(""), None);
        unregister("test.injected");
        standard::register();
        assert_eq!(injected_language("py").unwrap().name(), "python");
        assert_eq!(injected_language("JS").unwrap().name(), "javascript");
        assert_eq!(injected_language("mts").unwrap().name(), "typescript");
    }

    #[test]
    fn a_broken_grammar_says_why() {
        let mut broken = config("zzbroken", "zzbroken");
        broken.grammar = GrammarSource::Builtin("no-such-grammar".into());
        register("test.broken", vec![broken]);
        let language = language_by_name("zzbroken").unwrap();
        assert!(language.loaded_grammar().is_none());
        assert!(language.grammar().is_none());
        assert!(language.grammar_failed());
        assert!(
            language
                .grammar_error()
                .unwrap()
                .contains("no-such-grammar")
        );
        unregister("test.broken");
    }

    #[test]
    fn compiled_query_never_compiles() {
        // Its own language: other tests compile the queries of the registered ones.
        let mut own = config("zzquery", "zzquery");
        own.grammar = GrammarSource::Builtin("rust".into());
        own.highlights = tree_sitter_rust::HIGHLIGHTS_QUERY.into();
        register("test.query", vec![own]);
        let language = language_by_name("zzquery").unwrap();
        assert!(language.compiled_query().is_none());
        assert!(crate::HighlightMap::try_new(&language, &["keyword"]).is_none());
        assert!(
            language.compiled_query().is_none(),
            "try_new must not compile"
        );
        assert!(language.query().is_some());
        let map = crate::HighlightMap::try_new(&language, &["keyword"]).unwrap();
        let keyword = language
            .capture_names()
            .iter()
            .position(|name| *name == "keyword");
        assert_eq!(map.get(keyword.unwrap() as u32), Some(crate::Highlight(0)));
        unregister("test.query");
    }
}
