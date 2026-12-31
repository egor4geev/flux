//! The run panel (⌘4): an island under the editor with a tab for each run. A program has a terminal
//! there; tests have their list and what each of them printed. The panel owns the processes: a run
//! ends with its tab.

mod enums {
    pub(super) mod list_spot;
}

mod structs {
    pub(super) mod dragged_tests_edge;
    pub(super) mod ending_runs;
    pub(super) mod failure_card;
    pub(super) mod handoff;
    pub(super) mod panel_fit;
    pub(super) mod row_menu;
    pub(super) mod rows_key;
    pub(super) mod run_body;
    pub(super) mod run_panel;
    pub(super) mod sent_test;
    pub(super) mod tests_list;
}

mod implementations {
    mod agent_mark;
    mod card_view;
    mod choosing;
    mod dragged_tests_edge;
    mod ending;
    mod frame;
    mod handing_off;
    mod header;
    mod labels;
    mod list_spot;
    mod list_view;
    mod output;
    mod output_bar;
    mod panel_fit;
    mod row_menu;
    mod run_panel;
    mod starting;
    mod stopping;
    mod tests_list;
}

use enums::list_spot::ListSpot;
use structs::dragged_tests_edge::DraggedTestsEdge;
use structs::ending_runs::EndingRuns;
use structs::failure_card::FailureCard;
use structs::handoff::Handoff;
use structs::panel_fit::PanelFit;
use structs::row_menu::RowMenu;
use structs::rows_key::RowsKey;
use structs::run_body::RunBody;
pub(crate) use structs::run_panel::RunPanel;
use structs::sent_test::SentTest;
use structs::tests_list::TestsList;
