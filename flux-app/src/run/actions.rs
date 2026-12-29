//! Actions for launching, stopping, restarting, and configuring project run targets.

use gpui::{App, KeyBinding, actions};

actions!(
    run,
    [
        RunActive,
        StopActive,
        RestartActive,
        OpenConfigPopover,
        OpenConfigModal,
        ReloadConfigs,
        PopoverNext,
        PopoverPrev,
        PopoverConfirm,
        PopoverQuickRun,
        PopoverDismiss,
        ModalDismiss,
    ]
);

pub(crate) fn init(cx: &mut App) {
    let popover = Some("RunPopover");
    let modal = Some("RunConfigModal");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", PopoverNext, popover),
            KeyBinding::new("up", PopoverPrev, popover),
            KeyBinding::new("enter", PopoverConfirm, popover),
            KeyBinding::new("ctrl-r", PopoverQuickRun, popover),
            KeyBinding::new("escape", PopoverDismiss, popover),
            KeyBinding::new("escape", ModalDismiss, modal),
        ],
    );
}
