use crate::base::model::keymap::KeyOs;

impl KeyOs {
    /// The system Flux runs on.
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Windows
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::keymap::{keys_label, label, windows_keys};

    fn windows(action: &str, mac: &str) -> Vec<String> {
        windows_keys(action, mac)
    }

    #[test]
    fn jetbrains_keys_come_from_the_table_and_the_rest_by_rule() {
        assert_eq!(windows("editor::DeleteLine", "cmd-backspace"), ["ctrl-y"]);
        assert_eq!(windows("settings::Toggle", "cmd-,"), ["ctrl-alt-s"]);
        assert_eq!(windows("file_tree::ToggleOpen", "cmd-1"), ["alt-1"]);
        assert_eq!(
            windows("workspace::CloseTab", "cmd-w"),
            ["ctrl-f4", "ctrl-w"]
        );
        assert!(windows("flux::Hide", "cmd-h").is_empty());
        // Agents: Alt+Shift+1 arrives as alt-! (a shifted digit comes as its character), so the
        // `!` binding takes the key on Windows as `cmd-!` does on macOS.
        assert_eq!(
            windows("claude::ToggleClaude", "cmd-shift-1"),
            ["alt-shift-1"]
        );
        assert_eq!(windows("claude::ToggleClaude", "cmd-!"), ["alt-!"]);
        assert_eq!(windows("flows::Toggle", "cmd-shift-2"), ["alt-shift-2"]);
        assert_eq!(windows("flows::Toggle", "cmd-@"), ["alt-@"]);
        assert_eq!(windows("flows::Toggle", "cmd-\""), ["alt-\""]);
        // The order of the modifiers in the source doesn't matter.
        assert_eq!(
            windows("file_tree::CopyRelativePath", "shift-alt-cmd-c"),
            ["ctrl-alt-shift-c"]
        );
        // By rule.
        assert_eq!(windows("git::Commit", "cmd-k"), ["ctrl-k"]);
        assert_eq!(windows("git::Push", "cmd-shift-k"), ["ctrl-shift-k"]);
        assert_eq!(windows("navigation::FindUsages", "alt-f7"), ["alt-f7"]);
        assert_eq!(windows("x::ZoomOut", "cmd--"), ["ctrl--"]);
        assert_eq!(windows("x::Chord", "cmd-k cmd-s"), ["ctrl-k ctrl-s"]);
        assert_eq!(windows("x::Both", "ctrl-cmd-x"), ["ctrl-alt-x"]);
        assert_eq!(windows("x::Tab", "ctrl-tab"), ["ctrl-tab"]);
        assert_eq!(windows("", "alt-cmd-shift-t"), ["ctrl-alt-shift-t"]);
        // Another action with the same macOS keys goes by rule.
        assert_eq!(windows("input::Paste", "cmd-v"), ["ctrl-v"]);
    }

    #[test]
    fn mac_labels_read_the_windows_way() {
        let windows = |mac| label(KeyOs::Windows, mac).into_owned();
        assert_eq!(windows("⇧⌘F"), "Ctrl+Shift+F");
        assert_eq!(windows("⌘↵"), "Ctrl+Enter");
        assert_eq!(windows("⌥⇧↑"), "Alt+Shift+↑");
        assert_eq!(windows("⇧↑↓"), "Shift+↑↓");
        assert_eq!(windows("⇥"), "Tab");
        assert_eq!(windows("esc"), "Esc");
        assert_eq!(windows("⌃⌘→"), "Ctrl+→");
        assert_eq!(windows("⌘K ⌘S"), "Ctrl+K Ctrl+S");
        assert_eq!(windows("F7"), "F7");
        // Already Windows notation: as it is.
        assert_eq!(windows("Ctrl+Shift+P"), "Ctrl+Shift+P");
        assert_eq!(label(KeyOs::Mac, "⇧⌘F"), "⇧⌘F");
    }

    #[test]
    fn keys_read_as_labels_of_each_system() {
        assert_eq!(keys_label(KeyOs::Mac, "cmd-shift-p"), "⇧⌘P");
        assert_eq!(keys_label(KeyOs::Windows, "ctrl-shift-p"), "Ctrl+Shift+P");
        assert_eq!(keys_label(KeyOs::Windows, "ctrl-k ctrl-s"), "Ctrl+K Ctrl+S");
    }
}
