use std::path::Path;
use std::rc::Rc;

use flux_agent::{Entry, EntryKind, TaskItem};

use crate::ui::search::{SearchTexts, entry_texts};

impl SearchTexts {
    /// The texts of `entry` that the transcript marks.
    pub(in crate::ui::search) fn of(
        &mut self,
        entry: &Entry,
        root: &Path,
        tasks: &[TaskItem],
    ) -> Rc<[String]> {
        // The rest is short, and a tool's texts change with its state.
        let EntryKind::Text { text, .. } = &entry.kind else {
            return entry_texts(entry, root, tasks).into();
        };
        match self.read.get(&entry.id) {
            Some((length, texts)) if *length == text.len() => texts.clone(),
            _ => {
                let texts: Rc<[String]> = entry_texts(entry, root, tasks).into();
                self.read.insert(entry.id, (text.len(), texts.clone()));
                texts
            }
        }
    }
}
