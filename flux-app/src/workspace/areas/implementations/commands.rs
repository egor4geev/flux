//! The commands of the areas: moving a tab, going from area to area, closing several tabs.

use gpui::{App, Context, Div, KeyBinding, actions, prelude::*};

use crate::base::keymap::KeyOs;
use crate::project::actions::OpenInArea;
use crate::workspace::Workspace;
use crate::workspace::areas::TabArea;

actions!(
    workspace,
    [
        // The active tab goes to another area.
        OpenOnTheLeft,
        OpenOnTheRight,
        MoveToTheCenter,
        // The keyboard goes to another area.
        NextArea,
        PreviousArea,
        // The tabs of the strip with the keyboard.
        CloseOtherTabs,
        CloseTabsToTheRight,
        CloseAllTabs,
        // The active tab stays first in its strip, or goes back among the others.
        PinTab,
        UnpinTab,
        // The active tab's file.
        ShowInProjectTree,
        // The line with the file's folders under the tabs.
        TogglePathToFile,
    ]
);

/// The keys of a system: the next and the previous area, a tab to the left, to the right, to the
/// center. ⌥⇥ goes on from the terminals' panes (Next Splitter), the arrows take the tab with them;
/// on Windows ⌥⇥ is the system's, so the panes' keys there.
fn area_keys(os: KeyOs) -> [&'static [&'static str]; 5] {
    match os {
        KeyOs::Mac => [
            &["alt-tab"],
            &["alt-shift-tab"],
            &["ctrl-alt-cmd-left"],
            &["ctrl-alt-cmd-right"],
            &["ctrl-alt-cmd-down"],
        ],
        KeyOs::Windows => [
            &["ctrl-shift-]", "ctrl-}"],
            &["ctrl-shift-[", "ctrl-{"],
            &["alt-shift-left"],
            &["alt-shift-right"],
            &["alt-shift-home"],
        ],
    }
}

/// Binds the keys of this system: they are its own already, not to be translated.
pub(in crate::workspace) fn bind_keys(cx: &mut App) {
    let context = Some("Workspace");
    let [next, previous, left, right, center] = area_keys(KeyOs::current());
    cx.bind_keys(
        next.iter()
            .map(|keys| KeyBinding::new(keys, NextArea, context)),
    );
    cx.bind_keys(
        previous
            .iter()
            .map(|keys| KeyBinding::new(keys, PreviousArea, context)),
    );
    cx.bind_keys(
        left.iter()
            .map(|keys| KeyBinding::new(keys, OpenOnTheLeft, context)),
    );
    cx.bind_keys(
        right
            .iter()
            .map(|keys| KeyBinding::new(keys, OpenOnTheRight, context)),
    );
    cx.bind_keys(
        center
            .iter()
            .map(|keys| KeyBinding::new(keys, MoveToTheCenter, context)),
    );
}

/// The commands, registered on the window's root: those that do something now, so that the palette
/// and the menus offer no others.
pub(in crate::workspace) fn area_actions(
    root: Div,
    workspace: &Workspace,
    cx: &mut Context<Workspace>,
) -> Div {
    let places = workspace.tab_places();
    let area = places.get(workspace.active).map(|place| place.1);
    let closable = workspace.closable();
    let pinned = workspace.tabs.get(workspace.active).map(|tab| tab.pinned);
    let with_file = area.is_some() && workspace.active_path(cx).is_some();
    let leads = |to: TabArea| area.is_some_and(|area| area != to);
    let root = root
        .when(leads(TabArea::Left), |root| {
            root.on_action(cx.listener(|this, _: &OpenOnTheLeft, window, cx| {
                this.move_to_area(this.active, TabArea::Left, window, cx)
            }))
        })
        .when(leads(TabArea::Right), |root| {
            root.on_action(cx.listener(|this, _: &OpenOnTheRight, window, cx| {
                this.move_to_area(this.active, TabArea::Right, window, cx)
            }))
        })
        .when(leads(TabArea::Center), |root| {
            root.on_action(cx.listener(|this, _: &MoveToTheCenter, window, cx| {
                this.move_to_area(this.active, TabArea::Center, window, cx)
            }))
        })
        .when(workspace.areas.neighbor(&places, 1).is_some(), |root| {
            root.on_action(cx.listener(|this, _: &NextArea, window, cx| {
                this.step_area(1, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PreviousArea, window, cx| {
                this.step_area(-1, window, cx);
            }))
        })
        .on_action(cx.listener(|this, action: &OpenInArea, window, cx| {
            this.open_in_area(action.path.clone(), action.area, None, window, cx)
        }));
    root.when(area.is_some() && !closable.others.is_empty(), |root| {
        root.on_action(cx.listener(|this, _: &CloseOtherTabs, window, cx| {
            this.close_tabs(this.closable().others, window, cx)
        }))
    })
    .when(!closable.to_the_right.is_empty(), |root| {
        root.on_action(cx.listener(|this, _: &CloseTabsToTheRight, window, cx| {
            this.close_tabs(this.closable().to_the_right, window, cx)
        }))
    })
    .when(!closable.all.is_empty(), |root| {
        root.on_action(cx.listener(|this, _: &CloseAllTabs, window, cx| {
            this.close_tabs(this.closable().all, window, cx)
        }))
    })
    .when(pinned == Some(false), |root| {
        root.on_action(cx.listener(|this, _: &PinTab, _, cx| this.pin_active(true, cx)))
    })
    .when(pinned == Some(true), |root| {
        root.on_action(cx.listener(|this, _: &UnpinTab, _, cx| this.pin_active(false, cx)))
    })
    .on_action(cx.listener(|_, _: &TogglePathToFile, _, cx| {
        crate::base::settings::update_panels(cx, |panels| panels.breadcrumbs = !panels.breadcrumbs);
        cx.refresh_windows();
    }))
    .when(with_file && workspace.tree_panel().is_some(), |root| {
        root.on_action(
            cx.listener(|this, _: &ShowInProjectTree, window, cx| this.show_in_tree(window, cx)),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The check of the shared table of keys reads only bindings with their keys in place: these
    /// hold to its rules here.
    #[test]
    fn the_keys_belong_to_their_system() {
        for os in [KeyOs::Mac, KeyOs::Windows] {
            for keys in area_keys(os).concat() {
                assert!(gpui::Keystroke::parse(keys).is_ok(), "{keys}");
            }
        }
        for keys in area_keys(KeyOs::Windows).concat() {
            assert!(
                !keys.contains("cmd") && !keys.starts_with("alt-tab"),
                "{keys}"
            );
        }
    }
}
