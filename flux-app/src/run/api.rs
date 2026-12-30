//! What the window asks the run panel to run, and what the panel and the marks in the code tell the
//! window.

mod enums {
    pub(super) mod run_panel_event;
}

mod structs {
    pub(super) mod mark_clicked;
    pub(super) mod run_request;
}

mod implementations {
    mod run_request;
}

pub(crate) use enums::run_panel_event::RunPanelEvent;
pub(crate) use structs::mark_clicked::MarkClicked;
pub(crate) use structs::run_request::RunRequest;
