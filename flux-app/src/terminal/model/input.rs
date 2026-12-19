//! Input for the program: which keys and keystrokes it gets on each OS, and gpui's modifiers and
//! mouse buttons in flux-term's terms.

use flux_term::keys::Modifiers;
use flux_term::mouse;
use gpui::MouseButton;

use crate::base::keymap::KeyOs;

/// The keys the terminal leaves to its program over the window's bindings. On Windows Ctrl and a
/// letter, as ⌃ on macOS: the window's Ctrl+K (commit), Ctrl+T (update), Ctrl+R (replace) are ^K,
/// ^T, ^R here, as in the system's terminal — except Ctrl+V, which pastes; the terminal's find is
/// Ctrl+Shift+F then. None on macOS: the window's keys are ⌘ there.
pub(crate) fn program_keys(os: KeyOs) -> Vec<String> {
    match os {
        KeyOs::Mac => Vec::new(),
        KeyOs::Windows => ('a'..='z')
            .filter(|letter| *letter != 'v')
            .map(|letter| format!("ctrl-{letter}"))
            .collect(),
    }
}

/// Whether `keystroke` copies the selection, when there is one, instead of going to the program:
/// Ctrl+C on Windows, as in the system's terminal (without a selection it's ^C); on macOS ⌘C is
/// bound to [`Copy`](crate::terminal::actions::Copy) and ⌃C is always the program's.
pub(crate) fn copies_selection(os: KeyOs, keystroke: &gpui::Keystroke) -> bool {
    os == KeyOs::Windows
        && keystroke.key == "c"
        && keystroke.modifiers == gpui::Modifiers::control()
}

pub(crate) fn key_modifiers(modifiers: &gpui::Modifiers) -> Modifiers {
    Modifiers {
        control: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        command: modifiers.platform,
    }
}

pub(crate) fn term_button(button: MouseButton) -> Option<mouse::MouseButton> {
    match button {
        MouseButton::Left => Some(mouse::MouseButton::Left),
        MouseButton::Middle => Some(mouse::MouseButton::Middle),
        MouseButton::Right => Some(mouse::MouseButton::Right),
        MouseButton::Navigate(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keystroke(text: &str) -> gpui::Keystroke {
        gpui::Keystroke::parse(text).unwrap()
    }

    /// Windows: Ctrl+C copies a selection; Ctrl+Shift+C is bound to Copy, ⌃C on macOS is the
    /// program's.
    #[test]
    fn ctrl_c_copies_a_selection_on_windows_only() {
        assert!(copies_selection(KeyOs::Windows, &keystroke("ctrl-c")));
        assert!(!copies_selection(
            KeyOs::Windows,
            &keystroke("ctrl-shift-c")
        ));
        assert!(!copies_selection(KeyOs::Windows, &keystroke("ctrl-x")));
        assert!(!copies_selection(KeyOs::Mac, &keystroke("ctrl-c")));
    }

    /// Windows: Ctrl and a letter go to the program over the window's keys, except Ctrl+V (paste).
    #[test]
    fn ctrl_letters_belong_to_the_program_on_windows() {
        let keys = program_keys(KeyOs::Windows);
        assert!(keys.contains(&"ctrl-c".to_string()));
        assert!(keys.contains(&"ctrl-k".to_string()));
        assert!(keys.contains(&"ctrl-w".to_string()));
        assert!(!keys.contains(&"ctrl-v".to_string()));
        assert_eq!(keys.len(), 25);
        assert!(program_keys(KeyOs::Mac).is_empty());
        let paste = crate::base::keymap::windows_keys("terminal::Paste", "cmd-v");
        assert_eq!(paste, ["ctrl-v", "ctrl-shift-v"]);
        assert_eq!(
            crate::base::keymap::windows_keys("terminal::Copy", "cmd-c"),
            ["ctrl-shift-c"]
        );
    }
}
