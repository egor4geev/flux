use crate::model::history::ConsoleState;

impl ConsoleState {
    pub fn is_empty(&self) -> bool {
        self.now.is_empty()
            && self.archived.is_empty()
            && self.folders.is_empty()
            && self.session_folders.is_empty()
            && self.session_parents.is_empty()
    }
}
