//! The runs of a window: a tab for each configuration that runs or ran, and how it is doing.

mod structs {
    pub(super) mod run_tab;
    pub(super) mod run_tabs;
}

mod implementations {
    mod run_tab;
    mod run_tabs;
}

pub(crate) use structs::run_tab::RunTab;
pub(crate) use structs::run_tabs::RunTabs;
