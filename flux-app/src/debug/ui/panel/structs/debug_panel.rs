use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{Entity, FocusHandle, Subscription};

use crate::base::components as ui;
use crate::base::input::TextInput;
use crate::debug::ui::panel::{ConsolePane, Panes, RowMenu, StackList, ValueList};
use crate::debug::{BreakpointsList, Debugger};
use crate::terminal::TerminalView;

/// The debug panel of a window.
pub(crate) struct DebugPanel {
    pub(in crate::debug::ui::panel) debugger: Entity<Debugger>,
    pub(in crate::debug::ui::panel) root: Option<PathBuf>,

    // --- What is shown ---
    pub(in crate::debug::ui::panel) panes: Panes,
    pub(in crate::debug::ui::panel) stack: StackList,
    pub(in crate::debug::ui::panel) values: ValueList,
    pub(in crate::debug::ui::panel) breakpoints: Entity<BreakpointsList>,
    pub(in crate::debug::ui::panel) console: ConsolePane,
    pub(in crate::debug::ui::panel) menu: Option<RowMenu>,
    /// The text of the exception, to select and copy.
    pub(in crate::debug::ui::panel) exception: Entity<TextInput>,
    /// The debugger's words about a failure and the screen with them, to select and copy.
    pub(in crate::debug::ui::panel) words: Option<(String, Entity<TerminalView>)>,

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
