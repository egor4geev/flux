//! Injections (plugin API 0.4): documents of other languages inside a document — the JavaScript of
//! an HTML `<script>`, the Rust of a Markdown code block, the TypeScript of a Vue file's
//! `<script lang="ts">`, the expressions of a template.
//!
//! A language's injections query ([`LanguageConfig::injections`](crate::LanguageConfig)) marks
//! them as tree-sitter's injections queries do: `@injection.content` is the node whose text is the
//! embedded document; `@injection.language` is a node whose text names its language, or
//! `#set! injection.language "css"` names it ([`injected_language`]: by id, alias, extension);
//! `#set! injection.combined` makes all the matches of the pattern one document (a template's
//! `{{ }}` expressions); `#set! injection.include-children` keeps the content node's named children
//! in it (by default they are cut out: the `>` of a quoted code block). Text predicates (`#eq?`,
//! `#match?`, `#any-of?` and their `not-` forms) filter matches; captures starting with `_` are
//! helpers. A language that isn't installed leaves its text to the host.
//!
//! Each embedded document is a [`Layer`]: its language, the ranges of the text it is made of, its
//! tree — parsed with `Parser::set_included_ranges`, so its positions are the document's — and the
//! layers embedded in it in turn, down to [`MAX_DEPTH`].
//!
//! Incrementality. Edits shift the layers like the tree ([`edit_layers`]) and mark the ones whose
//! text they touch. A parse job ([`Injector`]) looks for injections again only where the host's
//! tree changed (its changed ranges and the edited text); elsewhere the old layers stay as they
//! are, trees and all. A layer found again with the same ranges and untouched keeps its tree; one
//! whose text changed is reparsed incrementally from its old tree. So typing in a file with a
//! hundred code blocks reparses one of them.

/// The enums, one per file.
mod enums {
    pub(super) mod host_ref;
}
/// The structs, one per file.
mod structs {
    pub(super) mod found;
    pub(super) mod injection_query;
    pub(super) mod injector;
    pub(super) mod interrupted;
    pub(super) mod layer;
    pub(super) mod new_state;
    pub(super) mod part;
    pub(super) mod pattern_settings;
}
/// Type implementations and related functions.
mod implementations {
    pub(super) mod content_ranges;
    mod injection_query;
    pub(super) mod injector;
    mod layer;
    pub(super) mod range_edits;
}

use enums::host_ref::HostRef;
use implementations::content_ranges::find;
pub(crate) use implementations::injector::MAX_DEPTH;
pub(crate) use implementations::range_edits::edit_bytes;
pub(crate) use implementations::range_edits::edit_layers;
pub(crate) use implementations::range_edits::merge_ranges;
use structs::found::Found;
pub(crate) use structs::injection_query::InjectionQuery;
pub(crate) use structs::injector::Injector;
pub(crate) use structs::interrupted::Interrupted;
pub(crate) use structs::layer::Layer;
use structs::new_state::NewState;
use structs::part::Part;
use structs::pattern_settings::PatternSettings;
