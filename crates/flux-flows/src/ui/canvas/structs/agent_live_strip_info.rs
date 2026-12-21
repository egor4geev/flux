use flux_flow::AgentStepSession;

pub(in crate::ui::canvas) struct AgentLiveStripInfo {
    pub(in crate::ui::canvas) label: String,
    pub(in crate::ui::canvas) working: bool,
    pub(in crate::ui::canvas) chat_target: Option<AgentStepSession>,
}
