use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::drafts::HeldDrafts;

impl gpui::Global for HeldDrafts {}

impl HeldDrafts {
    pub(crate) fn holds(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    pub(crate) fn hold(&mut self, id: &str) {
        self.ids.insert(id.to_string());
    }

    pub(crate) fn let_go(&mut self, id: &str) {
        self.ids.remove(id);
    }

    /// The id of a new chat's draft, held from now on.
    pub(crate) fn make(&mut self) -> String {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let started = since.unwrap_or_default().as_millis();
        self.made += 1;
        let id = format!("{started}-{}-{}", std::process::id(), self.made);
        self.hold(&id);
        id
    }
}
