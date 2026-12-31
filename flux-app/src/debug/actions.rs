//! The actions of debugging and their keys: breakpoints, their list and the settings of one.

use std::path::PathBuf;

use gpui::{Action, App, Bounds, KeyBinding, Pixels, actions};

use crate::debug::api::BreakpointField;

actions!(
    debug,
    [
        // On the caret's line.
        ToggleBreakpoint,
        ShowBreakpoints,
    ]
);

actions!(
    breakpoints_list,
    [
        SelectNext,
        SelectPrevious,
        SelectFirst,
        SelectLast,
        GoToBreakpoint,
        EnableBreakpoint,
        EditBreakpoint,
        RemoveBreakpoint,
        CloseList,
    ]
);

actions!(breakpoint_settings, [Save, Cancel, NextControl, FlipSwitch]);

/// The menu of a line without a breakpoint: sets one there, or first asks for `field` of it.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = debug, no_json)]
pub(crate) struct SetBreakpoint {
    pub(crate) path: PathBuf,
    /// From 0.
    pub(crate) line: usize,
    pub(crate) field: Option<BreakpointField>,
    /// Where the breakpoint would be: its settings open there.
    pub(crate) bounds: Bounds<Pixels>,
}

pub(crate) fn init(cx: &mut App) {
    let workspace = Some("Workspace");
    let list = Some("BreakpointsList");
    let settings = Some("BreakpointSettings");
    let switch = Some("BreakpointSwitch");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-f8", ToggleBreakpoint, workspace),
            KeyBinding::new("cmd-shift-f8", ShowBreakpoints, workspace),
            KeyBinding::new("down", SelectNext, list),
            KeyBinding::new("up", SelectPrevious, list),
            KeyBinding::new("home", SelectFirst, list),
            KeyBinding::new("end", SelectLast, list),
            KeyBinding::new("enter", GoToBreakpoint, list),
            KeyBinding::new("space", EnableBreakpoint, list),
            KeyBinding::new("f2", EditBreakpoint, list),
            KeyBinding::new("backspace", RemoveBreakpoint, list),
            KeyBinding::new("delete", RemoveBreakpoint, list),
            KeyBinding::new("escape", CloseList, list),
            KeyBinding::new("enter", Save, settings),
            KeyBinding::new("escape", Cancel, settings),
            KeyBinding::new("tab", NextControl, settings),
            KeyBinding::new("shift-tab", NextControl, settings),
            KeyBinding::new("space", FlipSwitch, switch),
        ],
    );
}

#[cfg(test)]
mod tests {
    use crate::base::keymap::windows_keys;

    #[test]
    fn windows_has_its_own_keys_for_breakpoints() {
        assert_eq!(
            windows_keys("debug::ToggleBreakpoint", "cmd-f8"),
            ["ctrl-f8"]
        );
        assert_eq!(
            windows_keys("debug::ShowBreakpoints", "cmd-shift-f8"),
            ["ctrl-shift-f8"]
        );
    }
}
