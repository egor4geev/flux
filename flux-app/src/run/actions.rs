//! Actions for launching, stopping, restarting, and configuring project run targets.

use gpui::{App, actions};

actions!(
    run,
    [
        RunActive,
        StopActive,
        RestartActive,
        OpenConfigPopover,
        OpenConfigModal,
        ReloadConfigs,
    ]
);

pub(crate) fn init(_cx: &mut App) {}
