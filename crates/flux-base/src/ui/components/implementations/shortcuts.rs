//! Shortcuts as keycaps: the binding of an action in a window, its label.

use gpui::prelude::*;
use gpui::{
    Action, App, Div, FocusHandle, KeyBinding, KeyContext, Keymap, SharedString, Window, div, px,
};

use crate::keymap::keystroke_label;
use crate::keymap::{self, KeyOs};
use crate::theme::{self, UiColors};
use crate::ui::components::RADIUS_XS;

/// Shortcut keys as a quiet label: "⇧⌘F" → ⇧ ⌘ F, "⌘K ⌘S" → two groups. Modifiers get a sign each;
/// the rest of a group is a single key. A key in a box of its own is a [`keycap`]. A label written in macOS symbols reads the system's way on Windows
/// ("Ctrl+Shift+F" → Ctrl Shift F, [`keymap::label`]).
pub fn keys(label: &str, ui: UiColors) -> Div {
    let os = KeyOs::current();
    let label = keymap::label(os, label);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_1p5()
        .whitespace_nowrap()
        .font_family(theme::ui_font())
        .text_size(px(theme::TEXT_XS + 0.5))
        .text_color(ui.text_muted)
        .children(
            label
                .split(' ')
                .filter(|group| !group.is_empty())
                .map(|group| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .children(split_keys(os, group))
                }),
        )
}

/// A single key: a small rounded box with its symbol.
pub fn keycap(key: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .flex_none()
        .min_w(px(18.))
        .h(px(18.))
        .px_1()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_XS))
        .bg(ui.keycap)
        .border_1()
        .border_color(ui.keycap_border)
        .font_family(theme::ui_font())
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_muted)
        .child(key.into())
}

/// A keystroke group → keys: modifiers ⌃⌥⇧⌘ one by one, the remainder as a single key; on Windows
/// the parts between `+` ("Ctrl+Shift+F"), a `+` key included ("Ctrl++").
fn split_keys(os: KeyOs, group: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut rest = group;
    if os == KeyOs::Windows {
        while let Some((modifier, tail)) = rest.split_once('+') {
            if tail.is_empty() || !["Ctrl", "Alt", "Shift", "Win", "Fn"].contains(&modifier) {
                break;
            }
            keys.push(modifier.to_string());
            rest = tail;
        }
        if !rest.is_empty() {
            keys.push(rest.to_string());
        }
        return keys;
    }
    while let Some(c) = rest.chars().next().filter(|c| "⌃⌥⇧⌘".contains(*c)) {
        keys.push(c.to_string());
        rest = &rest[c.len_utf8()..];
    }
    if !rest.is_empty() {
        keys.push(rest.to_string());
    }
    keys
}

/// The shortcut of an action in the system's notation ("⇧⌘P", "Ctrl+Shift+P"), for tooltips and buttons: its first binding
/// that works at the window's level, else its first binding in the key context it has (a panel's
/// own keys). It doesn't depend on the focus: gpui's `Window::bindings_for_action` goes by the key
/// contexts of whatever the last frame painted last — a dialog, a tooltip, a popup — and the labels
/// came and went with them (part 10.1).
pub fn shortcut_for(action: &dyn Action, cx: &App) -> Option<SharedString> {
    action_binding(action, cx).map(|binding| shortcut_label(&binding))
}

/// The same, as if focus were in `focus`: a panel's buttons show its keys even when focus is
/// elsewhere (the tree header, the find bar buttons). Until the panel is drawn (its first frame),
/// as [`shortcut_for`].
pub fn shortcut_in(
    action: &dyn Action,
    focus: &FocusHandle,
    window: &Window,
    cx: &App,
) -> Option<SharedString> {
    match window.bindings_for_action_in(action, focus).first() {
        Some(binding) => Some(shortcut_label(binding)),
        None => shortcut_for(action, cx),
    }
}

/// The binding an action's label shows ([`shortcut_for`]).
pub fn action_binding(action: &dyn Action, cx: &App) -> Option<KeyBinding> {
    label_binding(&cx.key_bindings().borrow(), action)
}

/// Every binding of `action` that the window's own key context (`Workspace`) reaches and nothing
/// there shadows: the keys that work in a window. The label shows one of them
/// ([`action_binding`]), but the key may arrive as another — gpui gives a shifted digit as its
/// character, so ⇧⌘1 comes as ⌘! and only a `cmd-!` binding takes it.
pub fn window_bindings(action: &dyn Action, cx: &App) -> Vec<KeyBinding> {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    keymap
        .bindings_for_action(action)
        .filter(|binding| reaches_window(&keymap, binding, action))
        .cloned()
        .collect()
}

/// The first binding of `action` that the window's own key context (`Workspace`) reaches and
/// nothing there shadows, else the first binding it has in any context.
fn label_binding(keymap: &Keymap, action: &dyn Action) -> Option<KeyBinding> {
    let mut first = None;
    for binding in keymap.bindings_for_action(action) {
        if reaches_window(keymap, binding, action) {
            return Some(binding.clone());
        }
        first.get_or_insert_with(|| binding.clone());
    }
    first
}

/// Whether the window's own key context (`Workspace`) reaches `binding` of `action` and nothing
/// there shadows it.
fn reaches_window(keymap: &Keymap, binding: &KeyBinding, action: &dyn Action) -> bool {
    let mut window_level = KeyContext::default();
    window_level.add("Workspace");
    let (found, _) = keymap.bindings_for_input(binding.keystrokes(), &[window_level]);
    found
        .first()
        .is_some_and(|found| found.action().partial_eq(action))
}

/// A binding's keys in the system's notation ([`keystroke_label`]), a chord's keystrokes apart.
pub fn shortcut_label(binding: &KeyBinding) -> SharedString {
    binding
        .keystrokes()
        .iter()
        .map(|k| keystroke_label(k.modifiers(), k.key()))
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_split_into_keys() {
        let mac = |group| split_keys(KeyOs::Mac, group);
        assert_eq!(mac("⇧⌘F"), ["⇧", "⌘", "F"]);
        assert_eq!(mac("⌘PgUp"), ["⌘", "PgUp"]);
        assert_eq!(mac("F2"), ["F2"]);
        assert_eq!(mac("⌥⌘"), ["⌥", "⌘"]);
        let windows = |group| split_keys(KeyOs::Windows, group);
        assert_eq!(windows("Ctrl+Shift+F"), ["Ctrl", "Shift", "F"]);
        assert_eq!(windows("Ctrl+PgUp"), ["Ctrl", "PgUp"]);
        assert_eq!(windows("F2"), ["F2"]);
        assert_eq!(windows("Ctrl++"), ["Ctrl", "+"]);
        assert_eq!(windows("Shift+↑↓"), ["Shift", "↑↓"]);
        assert_eq!(windows("+"), ["+"]);
    }

    gpui::actions!(
        label_test,
        [
            Commit,
            ClearTerminal,
            MentionSelection,
            HideApp,
            NewTab,
            Unbound
        ]
    );

    /// The label's binding doesn't depend on where the focus is: the window's own key first (a
    /// context-dependent key goes to the window's action), else the action's binding wherever it
    /// works.
    #[test]
    fn labels_take_the_window_level_binding_then_any() {
        let keymap = Keymap::new(vec![
            KeyBinding::new("cmd-k", Commit, Some("Workspace")),
            KeyBinding::new("cmd-k", ClearTerminal, Some("Terminal")),
            KeyBinding::new("alt-cmd-k", MentionSelection, Some("Editor")),
            KeyBinding::new("cmd-h", HideApp, None),
            KeyBinding::new("cmd-t", NewTab, Some("Terminal")),
            KeyBinding::new("ctrl-t", NewTab, Some("Workspace")),
        ]);
        let label = |action: &dyn Action| {
            label_binding(&keymap, action).map(|binding| shortcut_label(&binding).to_string())
        };
        // The keys as they are bound, in the system's labels.
        let on = |mac, windows| match crate::keymap::KeyOs::current() {
            crate::keymap::KeyOs::Mac => Some(mac),
            crate::keymap::KeyOs::Windows => Some(windows),
        };
        assert_eq!(label(&Commit).as_deref(), on("⌘K", "Win+K"));
        assert_eq!(label(&ClearTerminal).as_deref(), on("⌘K", "Win+K"));
        assert_eq!(label(&MentionSelection).as_deref(), on("⌥⌘K", "Alt+Win+K"));
        assert_eq!(label(&HideApp).as_deref(), on("⌘H", "Win+H"));
        // Bound in a panel first, at the window's level after: the window's key is shown.
        assert_eq!(label(&NewTab).as_deref(), on("⌃T", "Ctrl+T"));
        assert_eq!(label(&Unbound), None);
    }
}
