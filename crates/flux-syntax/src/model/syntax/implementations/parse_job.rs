use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tree_sitter::{ParseOptions, ParseState, Point, Tree};

use crate::model::language::Language;
use crate::model::syntax::{ParseJob, ParseResult, new_parser};
use crate::model::text::{chunk_from, count_newlines};

impl ParseJob {
    /// The language being parsed.
    pub fn language(&self) -> &Arc<Language> {
        &self.language
    }

    /// Whether the job may parse a WebAssembly grammar — the document's, or an embedded one's (a
    /// language with injections may embed any): run it on a thread of its own
    /// ([`ParseJob::spawn`]), its scanner is a plugin's code.
    pub fn needs_own_thread(&self) -> bool {
        self.language.is_wasm() || self.language.has_injections() || self.injector.has_wasm()
    }

    /// Parses to completion. Also loads the grammar and compiles the language's queries, so the
    /// first highlighting on the UI thread doesn't pay milliseconds for them. A WebAssembly grammar
    /// is parsed under the watchdog ([`crate::services::wasm::PARSE_LIMIT`]), the embedded ones too.
    pub fn run(mut self) -> ParseResult {
        if self.tree.is_none() {
            let _watch = self
                .language
                .is_wasm()
                .then(|| crate::services::wasm::Watch::start(&self.language));
            self.language.query();
            self.language.injections();
            self.tree = self.parse(None);
        }
        // Without a deadline it always finishes.
        let _ = self.inject(None);
        self.into_result()
    }

    /// Runs the job ([`ParseJob::run`]) on a thread of its own and hands the result to `done`
    /// there. For a WebAssembly grammar ([`ParseJob::needs_own_thread`]): its scanner is a plugin's
    /// code that may never return, and then only this thread is stuck, not a thread of a pool. If
    /// the thread can't be made, the job is dropped and `done` is never called.
    pub fn spawn(self, done: impl FnOnce(ParseResult) + Send + 'static) {
        let thread = std::thread::Builder::new().name("flux-parse".into());
        if let Err(err) = thread.spawn(move || done(self.run())) {
            eprintln!("flux: can't start a parse: {err}");
        }
    }

    /// Parses for no longer than `budget`. If it doesn't finish in time, returns `Err` with the
    /// same job: the parser remembers where it stopped, and the next run continues from the same
    /// place. The budget is checked once every hundred parser steps, so a small text finishes even
    /// with a zero budget. A grammar that isn't loaded yet is not loaded here (it may take a while),
    /// and a WebAssembly grammar is never parsed here — this is for the UI thread, and its scanner
    /// may never return ([`crate::services::wasm`]): the job comes back for [`ParseJob::run`]. The same goes
    /// for the embedded documents: the job comes back at the first one it can't parse here.
    pub fn run_with_budget(mut self, budget: Duration) -> Result<ParseResult, ParseJob> {
        let not_loaded = self.parser.is_none() && self.language.loaded_grammar().is_none();
        let injections_not_ready = self.language.has_injections() && !self.language.is_ready();
        if self.language.is_wasm() || not_loaded || injections_not_ready {
            return Err(self);
        }
        // A budget that doesn't fit in an Instant is the same as no budget.
        let deadline = Instant::now().checked_add(budget);
        if self.tree.is_none() {
            match self.parse(deadline) {
                Some(tree) => self.tree = Some(tree),
                None => return Err(self),
            }
        }
        match self.inject(deadline) {
            ControlFlow::Continue(()) => Ok(self.into_result()),
            ControlFlow::Break(()) => Err(self),
        }
    }

    /// Finds and parses the embedded documents, once the document's tree is there.
    fn inject(&mut self, deadline: Option<Instant>) -> ControlFlow<()> {
        let Some(tree) = &self.tree else {
            return ControlFlow::Continue(());
        };
        match self.injector.run(
            &self.text,
            &self.language,
            tree,
            self.old_tree.as_ref(),
            deadline,
        ) {
            ControlFlow::Continue(()) => ControlFlow::Continue(()),
            ControlFlow::Break(_) => ControlFlow::Break(()),
        }
    }

    /// `deadline` is when to interrupt the parse; `None` means parse to completion.
    fn parse(&mut self, deadline: Option<Instant>) -> Option<Tree> {
        let language = self.language.clone();
        let Self {
            text,
            old_tree,
            parser,
            ..
        } = self;
        if parser.is_none() {
            *parser = new_parser(&language);
        }
        let parser = parser.as_mut()?;
        let mut read = |byte: usize, _: Point| chunk_from(text, byte);
        let Some(deadline) = deadline else {
            return parser.parse_with_options(&mut read, old_tree.as_ref(), None);
        };
        let mut progress = |_: &ParseState| {
            if Instant::now() >= deadline {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        };
        let options = ParseOptions::new().progress_callback(&mut progress);
        parser.parse_with_options(&mut read, old_tree.as_ref(), Some(options))
    }

    fn into_result(mut self) -> ParseResult {
        let newlines = self.newlines.unwrap_or_else(|| count_newlines(&self.text));
        let (layers, layer_parser) = self.injector.into_parts();
        // A WebAssembly grammar's parser goes back to its pool as soon as the parse ends, not with
        // the result to the tab.
        if self.language.is_wasm()
            && let Some(parser) = self.parser.take()
        {
            self.language.stores().give_back(parser);
        }
        ParseResult {
            tree: self.tree,
            layers,
            parser: self.parser,
            layer_parser,
            newlines,
            token: self.token,
            version: self.version,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::language::language_by_name;
    use crate::model::syntax::Syntax;
    use flux_core::Rope;

    fn assert_send_static<T: Send + 'static>() {}

    #[test]
    fn job_and_result_can_move_to_another_thread() {
        assert_send_static::<ParseJob>();
        assert_send_static::<ParseResult>();
        assert_send_static::<Syntax>();
    }

    #[test]
    fn job_runs_on_another_thread() {
        let text = Rope::from_str("fn main() { let x = 1; }\n");
        crate::standard::register();
        let mut syntax = Syntax::new(language_by_name("rust").unwrap());
        let job = syntax.parse_job(&text).unwrap();
        let result = std::thread::spawn(move || job.run()).join().unwrap();
        assert!(syntax.finish(result));
        let root = syntax.tree().unwrap().root_node();
        assert_eq!(root.kind(), "source_file");
        assert!(!root.has_error());
        assert_eq!(syntax.newlines, Some(1));
    }
}
