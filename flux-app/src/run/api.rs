//! What the window asks the run panel to run, and what the panel and the marks in the code tell the
//! window.

mod enums {
    pub(super) mod run_panel_event;
    pub(super) mod started_by;
    pub(super) mod stopped_by;
    pub(super) mod test_receiver;
}

mod structs {
    pub(super) mod agent_target;
    pub(super) mod mark_clicked;
    pub(super) mod run_request;
    pub(super) mod test_message;
}

mod implementations {
    mod agent_target;
    mod run_request;
    mod started_by;
}

pub(crate) use enums::run_panel_event::RunPanelEvent;
pub(crate) use enums::started_by::StartedBy;
pub(crate) use enums::stopped_by::StoppedBy;
pub(crate) use enums::test_receiver::TestReceiver;
pub(crate) use structs::agent_target::AgentTarget;
pub(crate) use structs::mark_clicked::MarkClicked;
pub(crate) use structs::run_request::RunRequest;
pub(crate) use structs::test_message::TestMessage;
