use flux_agent::UserInput;

/// A restart waiting for the old backend process to end before starting at `resume_at`.
pub(in crate::model::session) struct Restart {
    pub(in crate::model::session) resume_at: Option<String>,
    /// The edited message; `None` once a Stop took it back.
    pub(in crate::model::session) input: Option<UserInput>,
}
