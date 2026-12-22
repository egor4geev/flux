use crate::model::language::Language;
use crate::services::stores::GrammarParser;

/// A parser of the language; one of a WebAssembly grammar comes from the language's pool, with its
/// store.
pub(in crate::model::syntax) fn new_parser(language: &Language) -> Option<GrammarParser> {
    if language.is_wasm() {
        return language.stores().take(language);
    }
    let grammar = language.grammar()?;
    let mut parser = GrammarParser::default();
    parser.set_language(grammar).ok()?;
    Some(parser)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::language::language_by_name;
    use crate::model::syntax::{ParseJob, ParseResult, Syntax};
    use flux_core::{ChangeSet, Rope};
    use std::sync::Arc;

    /// A WebAssembly language from the JSON fixture, under a name of its own: the registry of
    /// stores is shared by the tests running at the same time.
    fn wasm_json(name: &str) -> Arc<Language> {
        use crate::model::language::{GrammarSource, WasmModule};
        crate::standard::register();
        let mut config = language_by_name("json").unwrap().config().clone();
        config.name = name.into();
        config.extensions = vec![name.into()];
        config.file_names.clear();
        config.aliases.clear();
        config.grammar = GrammarSource::Wasm {
            name: "json".into(),
            module: WasmModule::Static(include_bytes!(
                "../../../../tests/fixtures/tree-sitter-json.wasm"
            )),
        };
        Arc::new(Language::new("test.stores", config))
    }

    /// The stores of `language` alive now: (all, parsing).
    fn stores_of(language: &str) -> (usize, usize) {
        let stores: Vec<_> = crate::grammar_stores()
            .into_iter()
            .filter(|store| store.language == language)
            .collect();
        let busy = stores.iter().filter(|store| store.busy).count();
        (stores.len(), busy)
    }

    /// A parser's WebAssembly store is counted while it lives — in a job on another thread too,
    /// waiting in its pool too — and no more once it is gone; a grammar built into Flux needs none.
    #[test]
    fn stores_are_counted_while_their_parsers_live() {
        crate::standard::register();
        let rust = language_by_name("rust").unwrap();
        assert!(!rust.is_wasm());
        assert!(new_parser(&rust).is_some_and(|parser| !parser.has_store()));

        let json = wasm_json("stores-test");
        let parser = new_parser(&json).unwrap();
        assert!(parser.has_store());
        assert_eq!(stores_of("stores-test"), (1, 1));
        let parser = std::thread::spawn(move || parser).join().unwrap();
        assert_eq!(stores_of("stores-test"), (1, 1));
        json.stores().give_back(parser);
        assert_eq!(stores_of("stores-test"), (1, 0), "waiting in the pool");
        drop(json);
        assert_eq!(stores_of("stores-test"), (0, 0), "gone with its language");
    }

    /// Tabs of one WebAssembly language share its pool: parses at the same time make stores of
    /// their own, and once they end the language keeps one. A store per tab took ≈ 1.15 MB each
    /// (39 stores ≈ 43 MB with 30 tabs of a plugin's Rust grammar).
    #[test]
    fn tabs_of_a_language_share_its_stores() {
        let json = wasm_json("stores-shared");
        let text = Rope::from_str("{\"a\": [1, 2, 3]}\n");
        let mut tabs: Vec<Syntax> = (0..4).map(|_| Syntax::new(json.clone())).collect();
        let jobs: Vec<ParseJob> = tabs
            .iter_mut()
            .map(|syntax| syntax.parse_job(&text).unwrap())
            .collect();
        // Taken all at once, as at a start that parses many tabs.
        let parsers: Vec<GrammarParser> = jobs.iter().map(|_| new_parser(&json).unwrap()).collect();
        assert_eq!(stores_of("stores-shared"), (4, 4));
        for parser in parsers {
            json.stores().give_back(parser);
        }
        assert_eq!(stores_of("stores-shared"), (1, 0), "the pool keeps one");

        let results: Vec<ParseResult> = jobs
            .into_iter()
            .map(|job| std::thread::spawn(move || job.run()))
            .map(|thread| thread.join().unwrap())
            .collect();
        for (syntax, result) in tabs.iter_mut().zip(results) {
            assert!(syntax.finish(result));
            assert_eq!(syntax.tree().unwrap().root_node().kind(), "document");
            assert!(syntax.parser.is_none(), "the tab keeps no store");
        }
        assert_eq!(stores_of("stores-shared"), (1, 0));

        // An edit parses incrementally in a store the tree didn't come from.
        let changes = ChangeSet::from_changes(text.len_chars(), [(7, 7, Some("0, ".into()))]);
        let mut edited = text.clone();
        changes.apply(&mut edited);
        let syntax = &mut tabs[0];
        syntax.edit(&text, &changes);
        let job = syntax.parse_job(&edited).unwrap();
        assert!(syntax.finish(job.run()));
        let root = syntax.tree().unwrap().root_node();
        assert!(!root.has_error());
        assert_eq!(root.to_sexp().matches("(number)").count(), 4);
        assert_eq!(stores_of("stores-shared"), (1, 0));
    }

    /// The layers' WebAssembly parses take their language's pooled store and give it back: a new
    /// store for every job took ≈ 1.15 MB and loaded each grammar again, at every keystroke.
    #[test]
    fn the_layers_parse_in_their_languages_pool() {
        use crate::model::language::{GrammarSource, WasmModule, register, unregister};
        crate::standard::register();
        let mut wasm = language_by_name("json").unwrap().config().clone();
        wasm.name = "layers-store-json".into();
        wasm.extensions = vec!["layers-store-json".into()];
        wasm.file_names.clear();
        wasm.aliases.clear();
        wasm.grammar = GrammarSource::Wasm {
            name: "json".into(),
            module: WasmModule::Static(include_bytes!(
                "../../../../tests/fixtures/tree-sitter-json.wasm"
            )),
        };
        let mut host = language_by_name("markdown").unwrap().config().clone();
        host.name = "layers-store-md".into();
        host.extensions = vec!["layers-store-md".into()];
        host.aliases.clear();
        host.injections = "(fenced_code_block (info_string (language) @injection.language) \
                           (code_fence_content) @injection.content)"
            .into();
        register("test.layers-store", vec![wasm, host]);
        let parse = |syntax: &mut Syntax, text: &Rope| {
            while let Some(job) = syntax.parse_job(text) {
                assert!(syntax.finish(job.run()));
            }
        };
        let json = language_by_name("layers-store-json").unwrap();
        let text = Rope::from_str("# Title\n\n```layers-store-json\n{\"a\": [1, 2]}\n```\n");
        let mut syntax = Syntax::new(language_by_name("layers-store-md").unwrap());
        parse(&mut syntax, &text);
        assert_eq!(syntax.injections().len(), 1, "the fence is a layer");
        let first = json.stores().waiting_keys();
        assert_eq!(first.len(), 1, "the fence's store waits in its pool");
        assert!(
            syntax
                .layer_parser
                .as_ref()
                .is_none_or(|parser| !parser.has_store()),
            "the layers' own parser has no store"
        );

        // An edit inside the fence: its layer is parsed again, in the same store.
        let at = text.to_string().find("2]").unwrap();
        let changes = ChangeSet::from_changes(text.len_chars(), [(at, at, Some("3, ".into()))]);
        syntax.edit(&text, &changes);
        let mut edited = text.clone();
        changes.apply(&mut edited);
        parse(&mut syntax, &edited);
        assert_eq!(json.stores().waiting_keys(), first);
        assert_eq!(stores_of("layers-store-json"), (1, 0));
        unregister("test.layers-store");
    }
}
