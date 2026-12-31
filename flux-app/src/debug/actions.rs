//! The actions of debugging and their keys: the program, the panel, breakpoints with their list and
//! the settings of one.

use std::path::PathBuf;

use gpui::{Action, App, Bounds, KeyBinding, NoAction, Pixels, actions};

use crate::debug::api::BreakpointField;

actions!(
    debug,
    [
        // On the caret's line.
        ToggleBreakpoint,
        ShowBreakpoints,
        // The configuration of the title bar; what the caret stands in; the mark in the code whose
        // menu was opened last.
        DebugActive,
        DebugAtCaret,
        DebugMark,
        Continue,
        Pause,
        StepOver,
        StepInto,
        StepOut,
        RunToCaret,
        Restart,
        Stop,
    ]
);

// The panel: the key brings it with the keyboard in it, the button on the strip only shows it.
actions!(
    debug_panel,
    [
        TogglePanel,
        SwitchPanel,
        FocusEditor,
        HidePanel,
        NextPart,
        PreviousPart,
        // Its lists: the calls, the values.
        SelectNextRow,
        SelectPreviousRow,
        CloseRow,
        OpenRow,
        GoToCode,
        CopyValue,
        CopyName,
        WatchValue,
        EditWatch,
        RemoveWatch,
        // A field with an expression.
        Confirm,
        LeaveField,
        EarlierQuestion,
        LaterQuestion,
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
    let panel = Some("DebugPanel");
    let rows = Some("DebugRows");
    let field = Some("DebugField");
    let console = Some("DebugConsole");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-f8", ToggleBreakpoint, workspace),
            KeyBinding::new("cmd-shift-f8", ShowBreakpoints, workspace),
            KeyBinding::new("ctrl-d", DebugActive, workspace),
            KeyBinding::new("ctrl-shift-d", DebugAtCaret, workspace),
            // The shell ends its input with ⌃D.
            KeyBinding::new("ctrl-d", NoAction, Some("Terminal && !hosted")),
            KeyBinding::new("ctrl-d", NoAction, Some("Terminal && reads_keys")),
            KeyBinding::new("f9", Continue, workspace),
            KeyBinding::new("f6", Pause, workspace),
            KeyBinding::new("f8", StepOver, workspace),
            KeyBinding::new("f7", StepInto, workspace),
            KeyBinding::new("shift-f8", StepOut, workspace),
            KeyBinding::new("alt-f9", RunToCaret, workspace),
            KeyBinding::new("cmd-5", TogglePanel, workspace),
            KeyBinding::new("ctrl-r", Restart, panel),
            KeyBinding::new("escape", FocusEditor, panel),
            KeyBinding::new("shift-escape", HidePanel, panel),
            KeyBinding::new("tab", NextPart, panel),
            KeyBinding::new("shift-tab", PreviousPart, panel),
            KeyBinding::new("down", SelectNextRow, rows),
            KeyBinding::new("up", SelectPreviousRow, rows),
            KeyBinding::new("left", CloseRow, rows),
            KeyBinding::new("right", OpenRow, rows),
            KeyBinding::new("enter", GoToCode, rows),
            KeyBinding::new("cmd-c", CopyValue, rows),
            KeyBinding::new("f2", EditWatch, rows),
            KeyBinding::new("backspace", RemoveWatch, rows),
            KeyBinding::new("delete", RemoveWatch, rows),
            KeyBinding::new("enter", Confirm, field),
            KeyBinding::new("escape", LeaveField, field),
            KeyBinding::new("up", EarlierQuestion, console),
            KeyBinding::new("down", LaterQuestion, console),
            KeyBinding::new("cmd-k", crate::terminal::actions::Clear, console),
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
    fn windows_starts_debugging_with_its_own_keys() {
        assert_eq!(windows_keys("debug::DebugActive", "ctrl-d"), ["shift-f9"]);
        assert_eq!(
            windows_keys("debug::DebugAtCaret", "ctrl-shift-d"),
            ["ctrl-shift-f9"]
        );
        assert_eq!(windows_keys("debug_panel::TogglePanel", "cmd-5"), ["alt-5"]);
        assert_eq!(windows_keys("run::StopActive", "cmd-f2"), ["ctrl-f2"]);
        for (action, key) in [
            ("debug::Continue", "f9"),
            ("debug::Pause", "f6"),
            ("debug::StepOver", "f8"),
            ("debug::StepInto", "f7"),
            ("debug::StepOut", "shift-f8"),
            ("debug::RunToCaret", "alt-f9"),
        ] {
            assert_eq!(windows_keys(action, key), [key], "{action}");
        }
        // The terminal's own ⌃D needs no guard there.
        assert!(windows_keys("zed::NoAction", "ctrl-d").is_empty());
    }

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
