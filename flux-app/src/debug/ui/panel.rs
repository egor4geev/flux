//! The debug panel (⌘5): an island under the editor with what is debugged — the threads and their
//! calls, the breakpoints, the values, the console — and the buttons that make the program go. The
//! session isn't here: it goes on while the panel is hidden.

mod enums {
    pub(super) mod driver_fit;
    pub(super) mod pane;
    pub(super) mod value_row;
}

mod structs {
    pub(super) mod bar_command;
    pub(super) mod console_pane;
    pub(super) mod debug_panel;
    pub(super) mod dragged_columns_edge;
    pub(super) mod edited_watch;
    pub(super) mod panel_fit;
    pub(super) mod panes;
    pub(super) mod row_menu;
    pub(super) mod stack_list;
    pub(super) mod value_list;
    pub(super) mod words_screen;
}

mod implementations {
    mod breakpoints;
    mod console;
    mod debug_panel;
    mod dragged_columns_edge;
    mod driver;
    mod failure_view;
    mod frame;
    mod header;
    mod list_keys;
    mod panel_fit;
    mod panes;
    mod row_menu;
    mod stack_keys;
    mod stack_view;
    mod value_keys;
    mod value_list;
    mod value_view;
}

use enums::driver_fit::DriverFit;
use enums::pane::Pane;
use enums::value_row::ValueRow;
use structs::bar_command::BarCommand;
use structs::console_pane::ConsolePane;
pub(crate) use structs::debug_panel::DebugPanel;
use structs::dragged_columns_edge::DraggedColumnsEdge;
use structs::edited_watch::EditedWatch;
use structs::panel_fit::PanelFit;
use structs::panes::Panes;
use structs::row_menu::RowMenu;
use structs::stack_list::StackList;
use structs::value_list::ValueList;
use structs::words_screen::WordsScreen;
