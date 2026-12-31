use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{Entity, FocusHandle, Subscription};

use crate::base::components as ui;
use crate::base::input::TextInput;
use crate::debug::api::AgentDriver;
use crate::debug::ui::panel::{ConsolePane, Panes, RowMenu, StackList, ValueList, WordsScreen};
use crate::debug::{BreakpointsList, Debugger};

/// The debug panel of a window.
pub(crate) struct DebugPanel {
    pub(in crate::debug::ui::panel) debugger: Entity<Debugger>,
    pub(in crate::debug::ui::panel) root: Option<PathBuf>,
    /// The agent whose session it is.
    pub(in crate::debug::ui::panel) driver: Option<AgentDriver>,

    // --- What is shown ---
    pub(in crate::debug::ui::panel) panes: Panes,
    pub(in crate::debug::ui::panel) stack: StackList,
    pub(in crate::debug::ui::panel) values: ValueList,
    pub(in crate::debug::ui::panel) breakpoints: Entity<BreakpointsList>,
    pub(in crate::debug::ui::panel) console: ConsolePane,
    pub(in crate::debug::ui::panel) menu: Option<RowMenu>,
    /// The text of the exception, to select and copy.
    pub(in crate::debug::ui::panel) exception: Entity<TextInput>,
    pub(in crate::debug::ui::panel) words: Option<WordsScreen>,

    // --- The frame ---
    pub(in crate::debug::ui::panel) height: ui::BottomIslandHeight,
    pub(in crate::debug::ui::panel) resizing: bool,
    /// The panel's width, as drawn last.
    pub(in crate::debug::ui::panel) width: Rc<Cell<f32>>,
    /// How much of it the left column has.
    pub(in crate::debug::ui::panel) share: f32,
    pub(in crate::debug::ui::panel) focus_handle: FocusHandle,
    pub(in crate::debug::ui::panel) left_tabs: Rc<ui::Segments>,
    pub(in crate::debug::ui::panel) right_tabs: Rc<ui::Segments>,
    pub(in crate::debug::ui::panel) single_tabs: Rc<ui::Segments>,
    pub(in crate::debug::ui::panel) _subscriptions: [Subscription; 3],
}
