use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, NoAction, Window, actions};

use crate::search::ui::quick_switch::{Level, QuickSwitch};
use crate::workspace::Workspace;

actions!(
    quick_switch,
    [
        Toggle,
        SelectTheme,
        SelectLandscape,
        SelectDensity,
        SelectScale,
        SelectInterfaceStyle,
        SelectFileIcons,
        SelectLanguage
    ]
);

// The popup's own keys; a namespace of their own keeps them out of the palette's names.
actions!(
    quick_switch_popup,
    [SelectNext, SelectPrevious, Confirm, Open, Back, Dismiss]
);

pub fn init(cx: &mut App) {
    let popup = Some("QuickSwitch");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("ctrl-`", Toggle, Some("Workspace")),
            // In a terminal ⌃` stays the program's (it sends NUL), as ⌃V does.
            KeyBinding::new("ctrl-`", NoAction, Some("Terminal")),
            KeyBinding::new("down", SelectNext, popup),
            KeyBinding::new("up", SelectPrevious, popup),
            KeyBinding::new("ctrl-n", SelectNext, popup),
            KeyBinding::new("ctrl-p", SelectPrevious, popup),
            KeyBinding::new("enter", Confirm, popup),
            KeyBinding::new("right", Open, popup),
            KeyBinding::new("left", Back, popup),
            KeyBinding::new("backspace", Back, popup),
            KeyBinding::new("escape", Dismiss, popup),
        ],
    );
}

/// The window's handlers of Quick Switch.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|workspace, _: &Toggle, window, cx| toggle(workspace, window, cx)))
        .on_action(cx.listener(|workspace, _: &SelectTheme, window, cx| {
            open(workspace, Level::Theme, window, cx)
        }))
        .on_action(
            cx.listener(|workspace, _: &SelectInterfaceStyle, window, cx| {
                open(workspace, Level::Style, window, cx)
            }),
        )
        .on_action(cx.listener(|workspace, _: &SelectLandscape, window, cx| {
            open(workspace, Level::Landscape, window, cx)
        }))
        .on_action(cx.listener(|workspace, _: &SelectDensity, window, cx| {
            open(workspace, Level::Density, window, cx)
        }))
        .on_action(cx.listener(|workspace, _: &SelectScale, window, cx| {
            open(workspace, Level::Scale, window, cx)
        }))
        .on_action(cx.listener(|workspace, _: &SelectFileIcons, window, cx| {
            open(workspace, Level::FileIcons, window, cx)
        }))
        .on_action(cx.listener(|workspace, _: &SelectLanguage, window, cx| {
            open(workspace, Level::Language, window, cx)
        }))
}

/// Opens Quick Switch, or closes it if open.
pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    open(workspace, Level::Root, window, cx);
}

/// Opens Quick Switch on a level (the palette's Select Theme… opens the themes right away).
fn open(workspace: &mut Workspace, level: Level, window: &mut Window, cx: &mut Context<Workspace>) {
    workspace.toggle_modal(window, cx, move |_, cx| QuickSwitch::new(level, cx));
}
