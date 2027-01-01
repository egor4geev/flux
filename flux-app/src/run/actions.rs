//! Actions for launching, stopping, restarting, and configuring project run targets, and those of
//! the run panel.

use gpui::{App, KeyBinding, NoAction, actions};

actions!(
    run,
    [
        RunActive,
        StopActive,
        RestartActive,
        // What the caret stands in: the test, its group, the program.
        RunAtCaret,
        // The menu of a mark in the code.
        RunMark,
        RunFileTests,
        ConfigureMark,
        OpenConfigPopover,
        OpenConfigModal,
        ReloadConfigs,
        PopoverNext,
        PopoverPrev,
        PopoverConfirm,
        PopoverQuickRun,
        PopoverDismiss,
        ModalDismiss,
        ModalSave,
    ]
);

// The panel: the key brings it with the keyboard in it, the button on the strip only shows it.
actions!(
    run_panel,
    [
        TogglePanel,
        SwitchPanel,
        FocusEditor,
        HidePanel,
        // The chat of the agent that has started the run in front.
        OpenAgentChat
    ]
);

// The list of tests: its keys, then the menu of a test.
actions!(
    run_tests,
    [
        SelectNext,
        SelectPrevious,
        CloseGroup,
        OpenGroup,
        // The code of the test.
        GoToTest,
        FindTest,
        LeaveSearch,
        BackToList,
        RunTest,
        DebugTest,
        SendTest,
        CopyTestName,
        // The card with what goes to the agent.
        SendCard,
        CloseCard,
    ]
);

pub(crate) fn init(cx: &mut App) {
    let workspace = Some("Workspace");
    let panel = Some("RunPanel");
    let tests = Some("RunTests");
    let search = Some("RunTestsSearch");
    let card = Some("RunFailureCard");
    let popover = Some("RunPopover");
    let modal = Some("RunConfigModal");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("ctrl-r", RunActive, workspace),
            KeyBinding::new("cmd-f2", StopActive, workspace),
            KeyBinding::new("ctrl-shift-r", RunAtCaret, workspace),
            KeyBinding::new("cmd-4", TogglePanel, workspace),
            // The shell looks through its history with ⌃R. In the run panel there is no shell: the
            // key and Esc are the program's when it reads the keys itself.
            KeyBinding::new("ctrl-r", NoAction, Some("Terminal && !hosted")),
            KeyBinding::new("ctrl-r", NoAction, Some("Terminal && reads_keys")),
            KeyBinding::new("escape", NoAction, Some("Terminal && reads_keys")),
            // Here it is about the run in front.
            KeyBinding::new("ctrl-r", RestartActive, panel),
            KeyBinding::new("escape", FocusEditor, panel),
            KeyBinding::new("shift-escape", HidePanel, panel),
            KeyBinding::new("cmd-w", crate::terminal::actions::ClosePane, panel),
            KeyBinding::new("cmd-f", FindTest, panel),
            KeyBinding::new("down", SelectNext, tests),
            KeyBinding::new("up", SelectPrevious, tests),
            KeyBinding::new("left", CloseGroup, tests),
            KeyBinding::new("right", OpenGroup, tests),
            KeyBinding::new("enter", GoToTest, tests),
            KeyBinding::new("escape", LeaveSearch, search),
            KeyBinding::new("down", BackToList, search),
            KeyBinding::new("enter", BackToList, search),
            KeyBinding::new("escape", CloseCard, card),
            KeyBinding::new("enter", SendCard, card),
            KeyBinding::new("down", PopoverNext, popover),
            KeyBinding::new("up", PopoverPrev, popover),
            KeyBinding::new("enter", PopoverConfirm, popover),
            KeyBinding::new("ctrl-r", PopoverQuickRun, popover),
            KeyBinding::new("escape", PopoverDismiss, popover),
            KeyBinding::new("escape", ModalDismiss, modal),
            KeyBinding::new("enter", ModalSave, modal),
        ],
    );
}
