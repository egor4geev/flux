//! Debugging in the capsule: the bug beside ▶; while the program is debugged, how it is doing and
//! the buttons that make it go.

use gpui::prelude::*;
use gpui::{AnyElement, App, SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::run::actions::StopActive;
use crate::run::ui::toolbar::implementations::capsule::{capsule_action_button, status_pill_frame};
use crate::run::ui::toolbar::structs::debugged_here::DebuggedHere;
use crate::run::ui::toolbar::structs::run_capsule_callbacks::{
    RunActionCallback, RunCapsuleCallbacks,
};

pub(super) fn debug_button(
    on_debug: RunActionCallback,
    keys: Option<SharedString>,
    ui: UiColors,
) -> AnyElement {
    capsule_action_button(
        "run-action-debug",
        IconName::Bug,
        ui.accent_text,
        tr("Start Debugging"),
        keys,
        on_debug,
        ui,
    )
}

/// How the program is doing: on the amber one a click goes to the line it stands at. In a `tight`
/// header the words are in the tooltip.
pub(super) fn debugging_pill(
    here: &DebuggedHere,
    tight: bool,
    on_show: RunActionCallback,
    ui: UiColors,
) -> AnyElement {
    let color = match (here.stands, here.launched) {
        (true, _) => ui.warning,
        (false, true) => ui.success,
        (false, false) => ui.info,
    };
    let dot = match here.stands {
        // Nothing moves while the program stands.
        true => div()
            .size(px(6.))
            .rounded_full()
            .bg(color)
            .into_any_element(),
        false => ui::pulse_dot("run-debug-dot", 6., color).into_any_element(),
    };
    status_pill_frame("run-pill-debug", color, ui)
        .font_family(theme::ui_font())
        .cursor_pointer()
        .tooltip(ui::tooltip(here.about.clone(), None))
        .on_click(move |_, window, cx| on_show(window, cx))
        .child(dot)
        .when(!tight, |pill| pill.child(here.words.clone()))
        .into_any_element()
}

pub(super) fn debugging_buttons(
    here: &DebuggedHere,
    callbacks: &RunCapsuleCallbacks,
    ui: UiColors,
    cx: &App,
) -> Vec<AnyElement> {
    let go = here.stands.then(|| {
        capsule_action_button(
            "run-debug-continue",
            IconName::Resume,
            ui.success,
            tr("Continue"),
            callbacks.continue_keys.clone(),
            callbacks.on_continue_debug.clone(),
            ui,
        )
    });
    let restart = here.launched.then(|| {
        capsule_action_button(
            "run-debug-restart",
            IconName::Refresh,
            ui.text_muted,
            tr("Restart Debugging"),
            None,
            callbacks.on_restart_debug.clone(),
            ui,
        )
    });
    let stop = capsule_action_button(
        "run-debug-stop",
        IconName::Stop,
        ui.error,
        match here.attached {
            true => tr("Disconnect"),
            false => tr("Stop Debugging"),
        },
        ui::shortcut_for(&StopActive, cx),
        callbacks.on_stop_debug.clone(),
        ui,
    );
    go.into_iter().chain(restart).chain([stop]).collect()
}
