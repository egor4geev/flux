use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::model::language::Language;
use crate::services::wasm::{Running, Watch, Watchdog, watch};

/// How long a parse of a WebAssembly grammar may run before the grammar counts as stuck. Far above
/// any honest parse: a 10 MB file (the largest Flux highlights) parses in about a second.
pub const PARSE_LIMIT: Duration = Duration::from_secs(5);

pub(in crate::services::wasm) static WATCHDOG: Mutex<Watchdog> = Mutex::new(Watchdog {
    running: Vec::new(),
    next_id: 0,
    started: false,
});

/// Wakes the watchdog's thread when a parse starts.
pub(in crate::services::wasm) static WAKE: Condvar = Condvar::new();

impl Watch {
    pub(crate) fn start(language: &Arc<Language>) -> Watch {
        Self::with_limit(language, PARSE_LIMIT)
    }

    pub(crate) fn with_limit(language: &Arc<Language>, limit: Duration) -> Watch {
        let mut watchdog = WATCHDOG.lock().unwrap();
        let id = watchdog.next_id;
        watchdog.next_id += 1;
        watchdog.running.push(Running {
            id,
            deadline: Instant::now() + limit,
            language: Arc::downgrade(language),
        });
        if !watchdog.started {
            watchdog.started = true;
            std::thread::Builder::new()
                .name("flux-grammar-watchdog".into())
                .spawn(watch)
                .ok();
        }
        WAKE.notify_one();
        Watch { id }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        WATCHDOG
            .lock()
            .unwrap()
            .running
            .retain(|running| running.id != self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::language::GrammarSource;
    use crate::{LanguageConfig, Precedence};

    fn language(name: &str) -> Arc<Language> {
        Arc::new(Language::new(
            "test.watchdog",
            LanguageConfig {
                name: name.into(),
                display_name: name.into(),
                extensions: Vec::new(),
                file_names: Vec::new(),
                file_patterns: Vec::new(),
                aliases: Vec::new(),
                grammar: GrammarSource::Builtin("javascript".into()),
                highlights: String::new(),
                injections: String::new(),
                precedence: Precedence::LastPattern,
            },
        ))
    }

    #[test]
    fn a_parse_past_its_limit_marks_the_grammar_failed() {
        let stuck = language("zz-stuck");
        let watch = Watch::with_limit(&stuck, Duration::from_millis(30));
        let fine = language("zz-fine");
        drop(Watch::with_limit(&fine, Duration::from_millis(30)));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !stuck.grammar_failed() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            stuck.grammar_error(),
            Some("the grammar stopped responding")
        );
        assert!(
            !fine.grammar_failed(),
            "a parse that returned in time is left alone"
        );
        // The stuck parse returns at last: the grammar stays off.
        drop(watch);
        assert!(stuck.grammar_failed());
    }
}
