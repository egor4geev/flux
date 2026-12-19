use flux_flow::AgentStepSession;

pub(in crate::flows::ui::canvas) struct AgentLiveStripInfo {
    pub(in crate::flows::ui::canvas) label: String,
    pub(in crate::flows::ui::canvas) working: bool,
    pub(in crate::flows::ui::canvas) chat_target: Option<AgentStepSession>,
}
