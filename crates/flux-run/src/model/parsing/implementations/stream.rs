use crate::TestEvent;
use crate::model::parsing::{RunParser, Stream, clean};
use std::time::Instant;

impl Stream {
    pub(crate) fn cancel_on(&mut self, stop: &std::sync::Arc<std::sync::atomic::AtomicBool>) {
        self.paths.stop = Some(stop.clone());
    }

    pub(crate) fn output(&mut self, text: &str) -> String {
        let styled = clean(text, true);
        self.paths.link(&styled, &self.paths.cwd.clone())
    }
    fn render(&mut self, events: &mut Vec<TestEvent>, plain: &str, original: &str) {
        events.retain_mut(|event| {
            let scope = match &*event {
                TestEvent::Finished(result) => Some(&result.test.scope),
                TestEvent::Started(test) | TestEvent::TestOutput { test, .. } => Some(&test.scope),
                TestEvent::Scope { scope, .. } | TestEvent::Whole(scope) => Some(scope),
                _ => None,
            };
            if scope.is_some_and(|s| {
                std::path::Path::new(s).is_absolute()
                    || s.split(['/', '\\']).any(|part| part == "..")
            }) {
                return false;
            }
            match event {
                TestEvent::Finished(result) if result.status == crate::TestStatus::Failed => {
                    self.failed.insert(result.test.clone());
                }
                TestEvent::Finished(result) if self.failed.contains(&result.test) => return false,
                TestEvent::Started(test) if self.failed.contains(test) => return false,
                _ => {}
            }
            true
        });
        let package = if self.go {
            events.iter().find_map(|e| match e {
                TestEvent::TestOutput { test, .. } => Some(self.paths.root.join(&test.scope)),
                _ => None,
            })
        } else {
            None
        };
        for event in events {
            if let TestEvent::Output(text) | TestEvent::TestOutput { text, .. } = event {
                if let Some(folder) = &package {
                    *text = self.paths.link(&clean(text, true), folder);
                } else if text.strip_suffix('\n') == Some(plain) {
                    *text = self.output(&format!("{original}\n"));
                } else {
                    *text = self.output(text)
                }
            }
        }
    }
}

impl RunParser for Stream {
    fn line(&mut self, line: &str, now: Instant, events: &mut Vec<TestEvent>) {
        let mut next = Vec::new();
        let plain = clean(line, false);
        self.parser.line(&plain, now, &mut next);
        self.render(&mut next, &plain, line);
        events.extend(next);
    }
    fn end(&mut self, report: Option<&str>, events: &mut Vec<TestEvent>) {
        let mut next = Vec::new();
        self.parser.end(report, &mut next);
        self.render(&mut next, "", "");
        events.extend(next);
    }
}
