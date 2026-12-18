use gpui::{Action, App, FocusHandle, Modifiers, SharedString, Window};

use crate::base::components as ui;
use crate::base::keymap::KeyOs;

/// The first key binding of an action where focus was, in the system's notation. Our primary
/// binding is registered first, with the alternates (`home` for cmd-left, `shift-backspace` for
/// backspace) after it. Without a focus, the window's own keys ([`ui::action_binding`]).
pub(in crate::search::ui::command_palette) fn keys_label(
    action: &dyn Action,
    focus: Option<&FocusHandle>,
    window: &Window,
    cx: &App,
) -> Option<SharedString> {
    let binding = match focus {
        Some(focus) => window
            .bindings_for_action_in(action, focus)
            .first()
            .cloned(),
        None => ui::action_binding(action, cx),
    };
    binding.map(|binding| ui::shortcut_label(&binding))
}

/// A keystroke in the notation of the system Flux runs on ([`keystroke_label_for`]).
pub fn keystroke_label(modifiers: &Modifiers, key: &str) -> String {
    keystroke_label_for(KeyOs::current(), modifiers, key)
}

/// A keystroke as `os` writes it: in macOS symbols, in the standard order ⌃⌥⇧⌘ (`cmd-shift-p` →
/// "⇧⌘P"); on Windows by name, Ctrl, Alt, Shift, then the key, joined by `+` (`ctrl-shift-p` →
/// "Ctrl+Shift+P").
pub fn keystroke_label_for(os: KeyOs, modifiers: &Modifiers, key: &str) -> String {
    if os == KeyOs::Windows {
        return windows_keystroke_label(modifiers, key);
    }
    let mut label = String::new();
    if modifiers.function {
        label.push_str("fn ");
    }
    for (on, symbol) in [
        (modifiers.control, '⌃'),
        (modifiers.alt, '⌥'),
        (modifiers.shift, '⇧'),
        (modifiers.platform, '⌘'),
    ] {
        if on {
            label.push(symbol);
        }
    }
    label.push_str(&key_label(key));
    label
}

/// Windows: Ctrl, Alt, Shift by name, then the key by name; arrows, PgUp/PgDn, Home/End and the
/// rest as on macOS ([`key_label`]).
fn windows_keystroke_label(modifiers: &Modifiers, key: &str) -> String {
    let mut parts: Vec<String> = [
        (modifiers.control, "Ctrl"),
        (modifiers.alt, "Alt"),
        (modifiers.shift, "Shift"),
        (modifiers.platform, "Win"),
        (modifiers.function, "Fn"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, name)| name.to_string())
    .collect();
    parts.push(match key {
        "enter" => "Enter".to_string(),
        "escape" => "Esc".to_string(),
        "backspace" => "Backspace".to_string(),
        "delete" => "Delete".to_string(),
        "insert" => "Insert".to_string(),
        "tab" => "Tab".to_string(),
        "space" => "Space".to_string(),
        key => key_label(key),
    });
    parts.join("+")
}

fn key_label(key: &str) -> String {
    let symbol = match key {
        "enter" => "↵",
        "escape" => "Esc",
        "backspace" => "⌫",
        "delete" => "⌦",
        "tab" => "⇥",
        "space" => "␣",
        "left" => "←",
        "right" => "→",
        "up" => "↑",
        "down" => "↓",
        "pageup" => "PgUp",
        "pagedown" => "PgDn",
        "home" => "Home",
        "end" => "End",
        key => {
            // A letter is uppercased, `f12` → "F12", anything else is left as is.
            let mut chars = key.chars();
            return match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            };
        }
    };
    symbol.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mac_label(keystroke: &str) -> String {
        let keystroke = gpui::Keystroke::parse(keystroke).unwrap();
        keystroke_label_for(KeyOs::Mac, &keystroke.modifiers, &keystroke.key)
    }

    fn windows_label(keystroke: &str) -> String {
        let keystroke = gpui::Keystroke::parse(keystroke).unwrap();
        keystroke_label_for(KeyOs::Windows, &keystroke.modifiers, &keystroke.key)
    }

    #[test]
    fn keystrokes_on_windows_use_names_joined_by_plus() {
        assert_eq!(windows_label("ctrl-shift-p"), "Ctrl+Shift+P");
        assert_eq!(windows_label("shift-alt-ctrl-z"), "Ctrl+Alt+Shift+Z");
        assert_eq!(windows_label("ctrl-enter"), "Ctrl+Enter");
        assert_eq!(windows_label("ctrl-backspace"), "Ctrl+Backspace");
        assert_eq!(windows_label("shift-delete"), "Shift+Delete");
        assert_eq!(windows_label("alt-insert"), "Alt+Insert");
        assert_eq!(windows_label("ctrl-tab"), "Ctrl+Tab");
        assert_eq!(windows_label("escape"), "Esc");
        assert_eq!(windows_label("space"), "Space");
        assert_eq!(windows_label("ctrl-alt-left"), "Ctrl+Alt+←");
        assert_eq!(windows_label("ctrl-pagedown"), "Ctrl+PgDn");
        assert_eq!(windows_label("ctrl-home"), "Ctrl+Home");
        assert_eq!(windows_label("ctrl-f4"), "Ctrl+F4");
        assert_eq!(windows_label("alt-1"), "Alt+1");
        assert_eq!(windows_label("ctrl-+"), "Ctrl++");
        assert_eq!(windows_label("alt-`"), "Alt+`");
    }

    #[test]
    fn keystrokes_use_mac_symbols_in_mac_order() {
        assert_eq!(mac_label("cmd-shift-p"), "⇧⌘P");
        assert_eq!(mac_label("alt-left"), "⌥←");
        assert_eq!(mac_label("ctrl-alt-shift-cmd-z"), "⌃⌥⇧⌘Z");
        assert_eq!(mac_label("cmd-}"), "⌘}");
        assert_eq!(mac_label("ctrl-tab"), "⌃⇥");
        assert_eq!(mac_label("enter"), "↵");
        assert_eq!(mac_label("escape"), "Esc");
        assert_eq!(mac_label("alt-backspace"), "⌥⌫");
        assert_eq!(mac_label("delete"), "⌦");
        assert_eq!(mac_label("pagedown"), "PgDn");
        assert_eq!(mac_label("space"), "␣");
        assert_eq!(mac_label("cmd-9"), "⌘9");
        assert_eq!(mac_label("f12"), "F12");
    }
}
