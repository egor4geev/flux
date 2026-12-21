use crate::event::EventSource;
use crate::model::security::RunSecurityContext;

impl RunSecurityContext {
    pub fn from_event(
        source: EventSource,
        origin_plugin_id: Option<String>,
        origin_target: Option<String>,
        flow_full_autonomy_confirmed: bool,
    ) -> Self {
        Self {
            tainted_by_foreign_text: source == EventSource::OtherPerson,
            did_write_code: false,
            flow_full_autonomy_confirmed,
            origin_plugin_id,
            origin_target,
            human_approved_draft: None,
        }
    }

    /// Marks the run tainted (monotonic — cannot be undone).
    pub fn mark_tainted(&mut self) {
        self.tainted_by_foreign_text = true;
    }

    /// Invalidates any upstream human-approval grant (called whenever an agent runs after approval).
    pub fn invalidate_human_approval(&mut self) {
        self.human_approved_draft = None;
    }
}
