use flux_flow::Flow;

use crate::flows::ui::editor::UndoHistory;

const MAX_UNDO_STEPS: usize = 50;

impl UndoHistory {
    pub(in crate::flows::ui::editor) fn push(&mut self, before: Flow) {
        self.past.push(before);
        if self.past.len() > MAX_UNDO_STEPS {
            self.past.remove(0);
        }
        self.future.clear();
    }
}
