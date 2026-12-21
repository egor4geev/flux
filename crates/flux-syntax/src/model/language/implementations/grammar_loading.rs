use tree_sitter::Query;

use crate::model::language::{GrammarSource, builtin_grammar};
use crate::services::wasm;

/// Loads a grammar and checks its ABI against the linked tree-sitter.
pub(in crate::model::language) fn load_grammar(
    source: &GrammarSource,
) -> Result<tree_sitter::Language, String> {
    let grammar = match source {
        GrammarSource::Builtin(name) => {
            builtin_grammar(name).ok_or_else(|| format!("no grammar \"{name}\" in Flux"))?
        }
        GrammarSource::Wasm { name, module } => wasm::load(name, &module.bytes()?)?,
    };
    let abi = grammar.abi_version();
    let supported = tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION..=tree_sitter::LANGUAGE_VERSION;
    if !supported.contains(&abi) {
        return Err(format!(
            "the grammar's ABI {abi} is not supported (Flux reads {}–{})",
            supported.start(),
            supported.end()
        ));
    }
    Ok(grammar)
}

/// Predicates that [`tree_sitter::QueryCursor`] checks itself: `#eq?`, `#match?`, `#any-of?` and
/// their `not-`/`any-` variants. It skips the others, and so do we:
/// - `#is-not? local` (and any `#is-not?`): we don't track local variables, so no node is "local":
///   the condition is satisfied and the pattern applies;
/// - `#set!`: pattern properties are needed by injections ([`crate::model::injection`]) and locals, not by
///   highlighting;
/// - unknown general predicates (`#lua-match?`…): like tree-sitter-highlight, we don't filter the
///   match.
///
/// The only exception is `#is?`: we have no way to assert a property, so such patterns are disabled
/// rather than firing on everything.
pub(in crate::model::language) fn disable_property_patterns(query: &mut Query) {
    for pattern in 0..query.pattern_count() {
        if query
            .property_predicates(pattern)
            .iter()
            .any(|(_, is_positive)| *is_positive)
        {
            query.disable_pattern(pattern);
        }
    }
}
