use flux_agent::UserInput;

/// A restart waiting for the old backend process to end before starting at `resume_at`.
pub(in crate::model::session) struct Restart {
    pub(in crate::model::session) resume_at: Option<String>,
    pub(in crate::model::session) input: UserInput,
}
