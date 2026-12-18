//! Keys as text: reading a stroke, and its label on each system.

use std::borrow::Cow;

use crate::base::model::keymap::{KeyOs, Stroke, windows_keys};

/// `alt-shift-cmd-c`, `cmd--`, `cmd-k cmd-s` → keystrokes; none if a keystroke has no key.
pub(in crate::base::model::keymap) fn parse(keys: &str) -> Option<Vec<Stroke>> {
    keys.split_whitespace()
        .map(|source| {
            let mut stroke = Stroke {
                control: false,
                alt: false,
                shift: false,
                platform: false,
                function: false,
                key: String::new(),
            };
            let mut rest = source;
            while let Some((modifier, tail)) = rest.split_once('-') {
                if tail.is_empty() {
                    break;
                }
                match modifier {
                    "ctrl" | "control" => stroke.control = true,
                    "alt" | "option" => stroke.alt = true,
                    "shift" => stroke.shift = true,
                    "cmd" | "super" | "win" | "platform" => stroke.platform = true,
                    "fn" => stroke.function = true,
                    _ => break,
                }
                rest = tail;
            }
            (!rest.is_empty()).then(|| Stroke {
                key: rest.to_string(),
                ..stroke
            })
        })
        .collect()
}

/// Whether the modifiers are ⌘ alone on macOS, Ctrl alone on Windows (Fn aside): ⌘-click goes to a
/// definition or opens a link, Ctrl+click on Windows.
pub fn secondary_alone(os: KeyOs, modifiers: &gpui::Modifiers) -> bool {
    let (secondary, other) = match os {
        KeyOs::Mac => (modifiers.platform, modifiers.control),
        KeyOs::Windows => (modifiers.control, modifiers.platform),
    };
    secondary && !other && !modifiers.shift && !modifiers.alt
}

/// A label written in macOS symbols ("⇧⌘F", "⌘↵", "⇧↑↓", "esc") in the system's notation: as it is
/// on macOS; on Windows the modifiers by name in the order Ctrl, Alt, Shift, joined by `+`, and the
/// keys by name ("Ctrl+Shift+F", "Ctrl+Enter", "Shift+↑↓", "Esc"). A label already in Windows
/// notation stays as it is. Groups (a chord's keystrokes) stay apart.
pub fn label(os: KeyOs, mac: &str) -> Cow<'_, str> {
    if os == KeyOs::Mac {
        return Cow::Borrowed(mac);
    }
    let groups: Vec<String> = mac
        .split(' ')
        .map(|group| {
            let mut modifiers = [false; 3];
            let mut rest = group;
            while let Some(c) = rest.chars().next().filter(|c| "⌃⌥⇧⌘".contains(*c)) {
                let index = match c {
                    '⌃' | '⌘' => 0,
                    '⌥' => 1,
                    _ => 2,
                };
                modifiers[index] = true;
                rest = &rest[c.len_utf8()..];
            }
            let key = match rest {
                "↵" => "Enter",
                "⌫" => "Backspace",
                "⌦" => "Delete",
                "⇥" => "Tab",
                "␣" => "Space",
                "esc" | "⎋" => "Esc",
                key => key,
            };
            let mut parts: Vec<&str> = ["Ctrl", "Alt", "Shift"]
                .into_iter()
                .zip(modifiers)
                .filter_map(|(name, on)| on.then_some(name))
                .collect();
            if !key.is_empty() {
                parts.push(key);
            }
            parts.join("+")
        })
        .collect();
    Cow::Owned(groups.join(" "))
}

/// The label of the keys `mac` (macOS keys) of the action named `action` on the system Flux runs
/// on, from [`WINDOWS_KEYS`](crate::base::model::keymap::implementations::key_bindings::WINDOWS_KEYS) — for text that names a key where no `App` is at hand; with one,
/// `ui::shortcut_for` reads the keymap itself.
pub fn shortcut(action: &str, mac: &str) -> String {
    let os = KeyOs::current();
    let keys = match os {
        KeyOs::Mac => mac.to_string(),
        KeyOs::Windows => windows_keys(action, mac)
            .into_iter()
            .next()
            .unwrap_or_default(),
    };
    keys_label(os, &keys)
}

/// Keys in gpui's notation (`cmd-shift-p`, `cmd-k cmd-s`) as a label of `os`.
pub fn keys_label(os: KeyOs, keys: &str) -> String {
    keys.split_whitespace()
        .filter_map(|keys| gpui::Keystroke::parse(keys).ok())
        .map(|keystroke| {
            crate::search::command_palette::keystroke_label_for(
                os,
                &keystroke.modifiers,
                &keystroke.key,
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmd_click_is_ctrl_click_on_windows() {
        let modifiers = |keys: &str| gpui::Keystroke::parse(keys).unwrap().modifiers;
        assert!(secondary_alone(KeyOs::Mac, &modifiers("cmd-a")));
        assert!(!secondary_alone(KeyOs::Mac, &modifiers("ctrl-a")));
        assert!(!secondary_alone(KeyOs::Mac, &modifiers("ctrl-cmd-a")));
        assert!(secondary_alone(KeyOs::Windows, &modifiers("ctrl-a")));
        assert!(!secondary_alone(KeyOs::Windows, &modifiers("ctrl-shift-a")));
        assert!(!secondary_alone(KeyOs::Windows, &modifiers("alt-a")));
    }
}
