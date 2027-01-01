//! Binding the keys: the macOS ones, their Windows counterparts, the system's own keys.

use gpui::{App, DummyKeyboardMapper, KeyBinding};

use crate::model::keymap::{KeyOs, Stroke, parse};

/// Registers bindings written in macOS keys: as they are on macOS, in Windows keys elsewhere (each
/// one through [`windows_keys`]; a binding may become none or several). Every Flux module binds its
/// keys through here; keys that are already the system's (copied from a registered binding) go to
/// `cx.bind_keys` directly.
pub fn bind_keys(cx: &mut App, bindings: impl IntoIterator<Item = KeyBinding>) {
    match KeyOs::current() {
        KeyOs::Mac => cx.bind_keys(bindings),
        KeyOs::Windows => cx.bind_keys(
            bindings
                .into_iter()
                .flat_map(|binding| windows_bindings(&binding)),
        ),
    }
}

/// A binding in macOS keys → its bindings in Windows keys: the same action and key context.
fn windows_bindings(binding: &KeyBinding) -> Vec<KeyBinding> {
    let mac = binding
        .keystrokes()
        .iter()
        .map(|keystroke| keystroke.inner().unparse())
        .collect::<Vec<_>>()
        .join(" ");
    windows_keys(binding.action().name(), &mac)
        .iter()
        .filter(|keys| !reserved_on_windows(keys))
        .filter_map(|keys| {
            KeyBinding::load(
                keys,
                binding.action().boxed_clone(),
                binding.predicate(),
                false,
                binding.action_input(),
                &DummyKeyboardMapper,
            )
            .ok()
        })
        .collect()
}

/// Keys written in macOS keys (a plugin's `keys`) in the keys of the system Flux runs on: as they
/// are on macOS, by rule elsewhere ([`windows_keys`] without an action of Flux).
pub fn system_keys(mac: &str) -> String {
    match KeyOs::current() {
        KeyOs::Mac => mac.to_string(),
        KeyOs::Windows => windows_keys("", mac).into_iter().next().unwrap_or_default(),
    }
}

/// The bindings whose Windows keys are not ⌘ → Ctrl, ⌥ → Alt: (the action's name, its macOS
/// keys, its Windows keys — none, one, or the main one and alternates). JetBrains' Windows keymap
/// where the macOS key is JetBrains'; the system's conventions for text editing and for the
/// terminal (as in Windows Terminal); a free key where the rule would give one that Windows keeps
/// for itself.
pub const WINDOWS_KEYS: &[(&str, &str, &[&str])] = &[
    // --- macOS only: hiding apps and minimizing are the system's business on Windows. ---
    ("flux::Hide", "cmd-h", &[]),
    ("flux::HideOthers", "alt-cmd-h", &[]),
    ("window::Minimize", "cmd-m", &[]),
    // JetBrains: Next / Previous Project Window (⌘` / ⇧⌘` on macOS). ⌘~ is how macOS may send ⇧⌘`.
    ("window::NextWindow", "cmd-`", &["ctrl-alt-]"]),
    ("window::PreviousWindow", "cmd-shift-`", &["ctrl-alt-["]),
    ("window::PreviousWindow", "cmd-~", &[]),
    // Quit: JetBrains has no key for Exit on Windows (Ctrl+Q is Quick Documentation); Alt+F4
    // closes the window by the system.
    ("workspace::Quit", "cmd-q", &[]),
    // JetBrains: Close Tab is Ctrl+F4; Ctrl+W as well, as everywhere on Windows (JetBrains' Extend
    // Selection, which Flux has not).
    ("workspace::CloseTab", "cmd-w", &["ctrl-f4", "ctrl-w"]),
    // JetBrains: Select Next / Previous Tab (⇧⌘] / ⇧⌘[ on macOS) — Alt+→ / Alt+←. macOS may send
    // ⇧⌘] as ⌘}; one binding is enough on Windows.
    ("workspace::NextTab", "cmd-}", &["alt-right"]),
    ("workspace::PrevTab", "cmd-{", &["alt-left"]),
    ("workspace::NextTab", "cmd-shift-]", &[]),
    ("workspace::PrevTab", "cmd-shift-[", &[]),
    // JetBrains: Settings (⌘,) — Ctrl+Alt+S.
    ("settings::Toggle", "cmd-,", &["ctrl-alt-s"]),
    (
        "lsp_servers_popup::ConfigureSelected",
        "cmd-,",
        &["ctrl-alt-s"],
    ),
    ("claude::OpenSettings", "cmd-,", &["ctrl-alt-s"]),
    // JetBrains: tool windows ⌘1 Project, ⌘9 Git, ⌘6 Problems, ⌘0 Commit — Alt+1, Alt+9, Alt+6, Alt+0.
    ("file_tree::ToggleOpen", "cmd-1", &["alt-1"]),
    ("git::ToggleGitWindow", "cmd-9", &["alt-9"]),
    ("diagnostics::ToggleProblems", "cmd-6", &["alt-6"]),
    ("run_panel::TogglePanel", "cmd-4", &["alt-4"]),
    // Running (⌃R): JetBrains' Shift+F10 opens the context menu here and Ctrl+R replaces, so it is
    // JetBrains' Rerun; the caret's test or program (⌃⇧R) as there.
    ("run::RunActive", "ctrl-r", &["ctrl-f5"]),
    ("run::RestartActive", "ctrl-r", &["ctrl-f5"]),
    ("run::PopoverQuickRun", "ctrl-r", &["ctrl-f5"]),
    ("run::RunAtCaret", "ctrl-shift-r", &["ctrl-shift-f10"]),
    // JetBrains: Debug — Shift+F9, Debug Context Configuration — Ctrl+Shift+F9; ⌃D ends the
    // input of a program in the terminal. The keys of the steps are the same on both systems.
    ("debug::DebugActive", "ctrl-d", &["shift-f9"]),
    ("debug::DebugAtCaret", "ctrl-shift-d", &["ctrl-shift-f9"]),
    ("zed::NoAction", "ctrl-d", &[]),
    ("debug::Restart", "ctrl-r", &["ctrl-f5"]),
    ("debug_panel::TogglePanel", "cmd-5", &["alt-5"]),
    ("git::ToggleCommitWindow", "cmd-0", &["alt-0"]),
    // JetBrains: VCS Operations Popup (⌃V) — Alt+`. The terminal's ⌃V guard isn't needed then:
    // Ctrl+V pastes there.
    ("git::VcsOperations", "ctrl-v", &["alt-`"]),
    ("zed::NoAction", "ctrl-v", &[]),
    // JetBrains: Go to Line (⌘L) — Ctrl+G.
    ("go_to_line::Toggle", "cmd-l", &["ctrl-g"]),
    // JetBrains: Find Next / Previous (⌘G / ⇧⌘G) — F3 / Shift+F3.
    ("find_bar::FindNext", "cmd-g", &["f3"]),
    ("find_bar::FindPrevious", "cmd-shift-g", &["shift-f3"]),
    // A plugin's own search in its window (API 0.5): the same keys as Flux's find.
    ("plugin_view::FindNext", "cmd-g", &["f3"]),
    ("plugin_view::FindPrevious", "cmd-shift-g", &["shift-f3"]),
    // The search options (⌥⌘C/W/R): Alt+C/W/R, the Windows keys of the same set; Ctrl+Alt+C
    // opens the Claude console.
    ("find_bar::ToggleCaseSensitive", "alt-cmd-c", &["alt-c"]),
    ("find_bar::ToggleWholeWord", "alt-cmd-w", &["alt-w"]),
    ("find_bar::ToggleRegex", "alt-cmd-r", &["alt-r"]),
    (
        "project_search::ToggleCaseSensitive",
        "alt-cmd-c",
        &["alt-c"],
    ),
    ("project_search::ToggleWholeWord", "alt-cmd-w", &["alt-w"]),
    ("project_search::ToggleRegex", "alt-cmd-r", &["alt-r"]),
    // Go to File: ⌘P as on macOS, plus JetBrains' Ctrl+Shift+N.
    ("file_finder::Toggle", "cmd-p", &["ctrl-p", "ctrl-shift-n"]),
    // JetBrains: Quick Documentation (F1 on macOS) — Ctrl+Q.
    ("editor::ShowHover", "f1", &["ctrl-q"]),
    // JetBrains: Back / Forward (⌘[ / ⌘]) — Ctrl+Alt+← / →; ⌥⌘←/→ map there too, once is enough.
    ("navigation::NavigateBack", "cmd-[", &["ctrl-alt-left"]),
    ("navigation::NavigateForward", "cmd-]", &["ctrl-alt-right"]),
    ("navigation::NavigateBack", "cmd-alt-left", &[]),
    ("navigation::NavigateForward", "cmd-alt-right", &[]),
    // JetBrains: Jump to Source (⌘↓) — F4, which these lists already have.
    ("commit_panel::JumpToSource", "cmd-down", &[]),
    ("file_tree::Open", "cmd-down", &["f4"]),
    // JetBrains: Copy Path (⇧⌘C) — Ctrl+Shift+C; Copy Path From Content Root — Ctrl+Alt+Shift+C.
    ("file_tree::CopyPath", "alt-cmd-c", &["ctrl-shift-c"]),
    ("commit_panel::CopyPath", "alt-cmd-c", &["ctrl-shift-c"]),
    (
        "file_tree::CopyRelativePath",
        "alt-shift-cmd-c",
        &["ctrl-alt-shift-c"],
    ),
    // JetBrains: New… in the project view (⌘N) — Alt+Insert; Ctrl+N there too, as on macOS.
    ("file_tree::NewFile", "cmd-n", &["alt-insert", "ctrl-n"]),
    // JetBrains: Delete (⌘⌫ in lists on macOS) — Delete.
    ("file_tree::MoveToTrash", "cmd-backspace", &["delete"]),
    ("commit_panel::Delete", "cmd-backspace", &["delete"]),
    ("stash_panel::Drop", "cmd-backspace", &["delete"]),
    (
        "claude_console::CloseSelected",
        "cmd-backspace",
        &["delete"],
    ),
    // A picker's entry: Shift+Delete, as a suggestion is removed on Windows; the picker's input
    // keeps Delete for its text.
    ("picker::DeleteSelected", "cmd-backspace", &["shift-delete"]),
    // Agents console: ⇧⌘1 → Alt+Shift+1; ⌘Esc stays as Ctrl+Alt+C. gpui delivers a shifted digit
    // as its character on both systems (⇧⌘1 comes as cmd-!, Alt+Shift+1 as alt-!), so the
    // shift-1 binding only gives the label and the `!` one takes the key.
    ("claude::ToggleClaude", "cmd-shift-1", &["alt-shift-1"]),
    ("claude::ToggleClaude", "cmd-!", &["alt-!"]),
    ("claude::ToggleClaude", "cmd-escape", &["ctrl-alt-c"]),
    // Automations: ⇧⌘2 → Alt+Shift+2; macOS/Windows send shifted 2 as `@` (US) or `"` (RU).
    ("flows::Toggle", "cmd-shift-2", &["alt-shift-2"]),
    ("flows::Toggle", "cmd-@", &["alt-@"]),
    ("flows::Toggle", "cmd-\"", &["alt-\""]),
    // Diff and merge: accept a change (⌃⌘→ / ⌃⌘←). The rule would give Ctrl+→ — a word.
    (
        "diff::RevertChange",
        "cmd-ctrl-right",
        &["ctrl-alt-shift-right"],
    ),
    (
        "merge_tool::AcceptLeftChange",
        "cmd-ctrl-right",
        &["ctrl-alt-shift-right"],
    ),
    (
        "merge_tool::AcceptRightChange",
        "cmd-ctrl-left",
        &["ctrl-alt-shift-left"],
    ),
    // A Markdown preview: the top / the bottom (⌘↑ / ⌘↓) — Ctrl+Home / Ctrl+End.
    ("markdown::ScrollToTop", "cmd-up", &["ctrl-home"]),
    ("markdown::ScrollToBottom", "cmd-down", &["ctrl-end"]),
    // --- The terminal, as in Windows Terminal: Ctrl+letters go to the program (^C, ^D, ^W, ^K…);
    // Ctrl+C copies a selection (`terminal::ui::view`), Ctrl+V pastes. ---
    ("terminal::Copy", "cmd-c", &["ctrl-shift-c"]),
    ("terminal::Paste", "cmd-v", &["ctrl-v", "ctrl-shift-v"]),
    ("terminal::SelectAll", "cmd-a", &["ctrl-shift-a"]),
    // Clear: no key on Windows (Ctrl+K is the program's; Ctrl+L clears the screen in shells).
    ("terminal::Clear", "cmd-k", &[]),
    ("terminal::ScrollToTop", "cmd-home", &["ctrl-shift-home"]),
    ("terminal::ScrollToBottom", "cmd-end", &["ctrl-shift-end"]),
    ("terminal::NewTerminal", "cmd-t", &["ctrl-shift-t"]),
    ("terminal::SplitRight", "cmd-d", &["ctrl-shift-d"]),
    ("terminal::SplitDown", "cmd-shift-d", &["ctrl-alt-shift-d"]),
    ("terminal::ClosePane", "cmd-w", &["ctrl-shift-w"]),
    // JetBrains: Next / Previous Splitter (⌥⇥ / ⌥⇧⇥) is Alt+Tab on Windows — the system's.
    (
        "terminal::FocusNextPane",
        "alt-tab",
        &["ctrl-shift-]", "ctrl-}"],
    ),
    (
        "terminal::FocusPreviousPane",
        "alt-shift-tab",
        &["ctrl-shift-[", "ctrl-{"],
    ),
    // --- Text editing: the editor (JetBrains) and the inputs (the system's). ---
    ("editor::MoveWordLeft", "alt-left", &["ctrl-left"]),
    ("editor::MoveWordRight", "alt-right", &["ctrl-right"]),
    (
        "editor::SelectWordLeft",
        "alt-shift-left",
        &["ctrl-shift-left"],
    ),
    (
        "editor::SelectWordRight",
        "alt-shift-right",
        &["ctrl-shift-right"],
    ),
    ("editor::MoveLineStart", "cmd-left", &[]),
    ("editor::MoveLineEnd", "cmd-right", &[]),
    ("editor::SelectLineStart", "cmd-shift-left", &[]),
    ("editor::SelectLineEnd", "cmd-shift-right", &[]),
    ("editor::MoveDocumentStart", "cmd-up", &["ctrl-home"]),
    ("editor::MoveDocumentEnd", "cmd-down", &["ctrl-end"]),
    (
        "editor::SelectDocumentStart",
        "cmd-shift-up",
        &["ctrl-shift-home"],
    ),
    (
        "editor::SelectDocumentEnd",
        "cmd-shift-down",
        &["ctrl-shift-end"],
    ),
    (
        "editor::DeleteWordBackward",
        "alt-backspace",
        &["ctrl-backspace"],
    ),
    // JetBrains: Delete Line (⌘⌫) — Ctrl+Y; Redo stays Ctrl+Shift+Z.
    ("editor::DeleteLine", "cmd-backspace", &["ctrl-y"]),
    // JetBrains: Block Comment (⌥⌘/) — Ctrl+Shift+/; Line Comment (⌘/) maps to Ctrl+/ by rule.
    ("editor::ToggleBlockComment", "alt-cmd-/", &["ctrl-shift-/"]),
    ("input::MoveWordLeft", "alt-left", &["ctrl-left"]),
    ("input::MoveWordRight", "alt-right", &["ctrl-right"]),
    (
        "input::SelectWordLeft",
        "alt-shift-left",
        &["ctrl-shift-left"],
    ),
    (
        "input::SelectWordRight",
        "alt-shift-right",
        &["ctrl-shift-right"],
    ),
    ("input::MoveLineStart", "cmd-left", &[]),
    ("input::MoveLineEnd", "cmd-right", &[]),
    ("input::SelectLineStart", "cmd-shift-left", &[]),
    ("input::SelectLineEnd", "cmd-shift-right", &[]),
    (
        "input::DeleteWordBackward",
        "alt-backspace",
        &["ctrl-backspace"],
    ),
    // Delete to the line's start (⌘⌫): Windows has no key for it, and Ctrl+Backspace is a word.
    ("input::DeleteToLineStart", "cmd-backspace", &[]),
    // Redo in an input: Ctrl+Shift+Z as in the editor, and Windows' Ctrl+Y (no Delete Line here).
    ("input::Redo", "cmd-shift-z", &["ctrl-shift-z", "ctrl-y"]),
    ("prompt_input::MoveWordLeft", "alt-left", &["ctrl-left"]),
    ("prompt_input::MoveWordRight", "alt-right", &["ctrl-right"]),
    (
        "prompt_input::SelectWordLeft",
        "alt-shift-left",
        &["ctrl-shift-left"],
    ),
    (
        "prompt_input::SelectWordRight",
        "alt-shift-right",
        &["ctrl-shift-right"],
    ),
    ("prompt_input::MoveLineStart", "cmd-left", &[]),
    ("prompt_input::MoveLineEnd", "cmd-right", &[]),
    ("prompt_input::SelectLineStart", "cmd-shift-left", &[]),
    ("prompt_input::SelectLineEnd", "cmd-shift-right", &[]),
    ("prompt_input::MoveToStart", "cmd-up", &["ctrl-home"]),
    ("prompt_input::MoveToEnd", "cmd-down", &["ctrl-end"]),
    (
        "prompt_input::SelectToStart",
        "cmd-shift-up",
        &["ctrl-shift-home"],
    ),
    (
        "prompt_input::SelectToEnd",
        "cmd-shift-down",
        &["ctrl-shift-end"],
    ),
    (
        "prompt_input::DeleteWordBackward",
        "alt-backspace",
        &["ctrl-backspace"],
    ),
    ("prompt_input::DeleteToLineStart", "cmd-backspace", &[]),
    (
        "prompt_input::Redo",
        "cmd-shift-z",
        &["ctrl-shift-z", "ctrl-y"],
    ),
];

/// The Windows keys of a binding written in macOS keys (`mac`, a chord's keystrokes apart) for the
/// action named `action` (`editor::DeleteLine`; empty for a plugin's): the table's
/// (`WINDOWS_KEYS`), else by rule — ⌘ → Ctrl, ⌥ → Alt, ⌃ and ⇧ as they are (⌃⌘ together →
/// Ctrl+Alt). The first is the one the labels show.
pub fn windows_keys(action: &str, mac: &str) -> Vec<String> {
    let Some(strokes) = parse(mac) else {
        return vec![mac.to_string()];
    };
    if let Some((_, _, keys)) = WINDOWS_KEYS
        .iter()
        .find(|(name, keys, _)| *name == action && parse(keys).as_ref() == Some(&strokes))
    {
        return keys.iter().map(|keys| keys.to_string()).collect();
    }
    let strokes: Vec<String> = strokes
        .into_iter()
        .map(|stroke| {
            Stroke {
                control: stroke.control || stroke.platform,
                alt: stroke.alt || (stroke.control && stroke.platform),
                platform: false,
                ..stroke
            }
            .unparse()
        })
        .collect();
    vec![strokes.join(" ")]
}

/// Whether Windows keeps `keys` for itself (the Start menu, switching windows, the Task Manager…)
/// or they hold the Windows key: Flux never binds these on Windows.
pub fn reserved_on_windows(keys: &str) -> bool {
    const RESERVED: &[&str] = &[
        "ctrl-escape",
        "ctrl-shift-escape",
        "alt-escape",
        "alt-shift-escape",
        "alt-tab",
        "alt-shift-tab",
        "ctrl-alt-tab",
        "alt-f4",
        "alt-space",
        "ctrl-alt-delete",
        "f10",
        "printscreen",
        "alt-printscreen",
    ];
    let Some(strokes) = parse(keys) else {
        return false;
    };
    strokes.iter().any(|stroke| {
        stroke.platform
            || RESERVED
                .iter()
                .any(|reserved| parse(reserved).as_deref() == Some(std::slice::from_ref(stroke)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_keeps_its_own_keys() {
        for keys in [
            "ctrl-escape",
            "ctrl-shift-escape",
            "alt-tab",
            "alt-f4",
            "alt-space",
            "f10",
            "cmd-e",
            "win-d",
        ] {
            assert!(reserved_on_windows(keys), "{keys}");
        }
        for keys in [
            "ctrl-alt-c",
            "shift-f10",
            "ctrl-f4",
            "alt-f12",
            "ctrl-shift-tab",
        ] {
            assert!(!reserved_on_windows(keys), "{keys}");
        }
    }

    /// A binding of Flux's sources: its file, macOS keys, action (as written) and key context
    /// (the argument as written).
    struct Source {
        file: String,
        keys: String,
        action: String,
        context: String,
        namespace: Option<String>,
    }

    /// Every `KeyBinding::new("keys", Action, context)` of Flux's sources, with the namespace of
    /// the action where the file declares it (`actions!(namespace, [...])`) or names it (`a::B`),
    /// else where the only declaration of that name is (`base::tab_strip`'s tab actions).
    fn sources() -> Vec<Source> {
        let mut files = crate::model::ui_sources::roots();
        let mut found = Vec::new();
        let mut declared_anywhere = Vec::new();
        while let Some(path) = files.pop() {
            if path.is_dir() {
                for entry in std::fs::read_dir(&path).unwrap() {
                    files.push(entry.unwrap().path());
                }
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let declared = declared_actions(&text);
            declared_anywhere.extend(declared.iter().cloned());
            let file = path.to_string_lossy().to_string();
            for (start, _) in text.match_indices("KeyBinding::new(") {
                let rest = text[start + "KeyBinding::new(".len()..].trim_start();
                let Some(rest) = rest.strip_prefix('"') else {
                    continue;
                };
                let Some((keys, rest)) = read_string_literal(rest) else {
                    continue;
                };
                let rest = rest.trim_start().trim_start_matches(',').trim_start();
                let action: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
                    .collect();
                let after = rest[action.len()..].trim_start();
                let after = match after.strip_prefix('(') {
                    // An action with a value: `ActivateTab(n - 1)`.
                    Some(inner) => inner.split_once(')').map_or("", |(_, tail)| tail),
                    None => after,
                };
                let context: String = after
                    .trim_start()
                    .trim_start_matches(',')
                    .trim_start()
                    .split([')', ','])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let short = action.rsplit("::").next().unwrap_or(&action);
                let namespace = match action.rsplit_once("::") {
                    Some((path, _)) => path.rsplit("::").next().map(str::to_string),
                    None => declared
                        .iter()
                        .find(|(_, name)| name == short)
                        .map(|(namespace, _)| namespace.clone()),
                };
                found.push(Source {
                    file: file.clone(),
                    keys,
                    action,
                    context,
                    namespace,
                });
            }
        }
        for source in found.iter_mut().filter(|source| source.namespace.is_none()) {
            let mut elsewhere = declared_anywhere
                .iter()
                .filter(|(_, name)| *name == source.action);
            if let (Some((namespace, _)), None) = (elsewhere.next(), elsewhere.next()) {
                source.namespace = Some(namespace.clone());
            }
        }
        found
    }

    /// Reads a Rust double-quoted string literal body starting right after the opening `"`,
    /// unescaping `\"` and `\\`.
    fn read_string_literal(s: &str) -> Option<(String, &str)> {
        let mut out = String::new();
        let mut chars = s.char_indices();
        while let Some((idx, ch)) = chars.next() {
            match ch {
                '\\' => {
                    let (_, escaped) = chars.next()?;
                    out.push(escaped);
                }
                '"' => return Some((out, &s[idx + 1..])),
                _ => out.push(ch),
            }
        }
        None
    }

    /// The (namespace, name) pairs of a file's `actions!` declarations.
    fn declared_actions(text: &str) -> Vec<(String, String)> {
        let mut found = Vec::new();
        for (start, _) in text.match_indices("actions!(") {
            let rest = &text[start + "actions!(".len()..];
            let Some((namespace, rest)) = rest.split_once(',') else {
                continue;
            };
            let Some((list, _)) = rest.split_once(']') else {
                continue;
            };
            for line in list.trim_start().trim_start_matches('[').lines() {
                let line = line.trim();
                if line.starts_with("//") {
                    continue;
                }
                for name in line.split(',') {
                    let name = name.trim();
                    if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                        found.push((namespace.trim().to_string(), name.to_string()));
                    }
                }
            }
        }
        found
    }

    fn full_name(source: &Source) -> String {
        let short = source.action.rsplit("::").next().unwrap_or(&source.action);
        match (&source.namespace, short) {
            (_, "NoAction") => "zed::NoAction".to_string(),
            (Some(namespace), short) => format!("{namespace}::{short}"),
            (None, short) => short.to_string(),
        }
    }

    #[test]
    fn the_sources_are_read() {
        let sources = sources();
        assert!(sources.len() > 500, "{}", sources.len());
        let delete_line = sources
            .iter()
            .find(|source| source.action == "DeleteLine")
            .unwrap();
        assert_eq!(full_name(delete_line), "editor::DeleteLine");
        assert_eq!(delete_line.keys, "cmd-backspace");
        assert_eq!(delete_line.context, "context");
        assert_eq!(
            windows_keys("editor::ToggleLineComment", "cmd-/"),
            vec!["ctrl-/"]
        );
        assert_eq!(
            windows_keys("editor::ToggleBlockComment", "alt-cmd-/"),
            vec!["ctrl-shift-/"]
        );
    }

    /// No Windows binding of Flux holds the Windows key or a key Windows keeps for itself, each
    /// parses, and every entry of the table is a binding of Flux (a renamed action or changed
    /// macOS keys would leave the entry behind).
    #[test]
    fn windows_bindings_are_clean() {
        let sources = sources();
        for source in &sources {
            for keys in windows_keys(&full_name(source), &source.keys) {
                assert!(
                    !reserved_on_windows(&keys) && !keys.contains("cmd"),
                    "{} {}: {} → {keys}",
                    source.file,
                    source.action,
                    source.keys
                );
                for keystroke in keys.split_whitespace() {
                    assert!(gpui::Keystroke::parse(keystroke).is_ok(), "{keys}");
                }
            }
        }
        for (action, mac, _) in WINDOWS_KEYS {
            assert!(
                sources.iter().any(|source| full_name(source) == *action
                    && parse(&source.keys) == parse(mac)),
                "{action} {mac} is not bound in the sources"
            );
        }
    }

    /// Two actions of one key context don't get the same Windows keys unless their macOS keys were
    /// the same as well (as `enter` on a list and in its input).
    #[test]
    fn windows_bindings_dont_collide() {
        use std::collections::HashMap;
        let sources = sources();
        let mut seen: HashMap<(String, String), (String, String)> = HashMap::new();
        for source in &sources {
            // A literal context is shared by every file; a variable is the file's own.
            let context = if source.context.starts_with("Some(\"") || source.context == "None" {
                source.context.clone()
            } else {
                format!("{}:{}", source.file, source.context)
            };
            for keys in windows_keys(&full_name(source), &source.keys) {
                let keys = parse(&keys).unwrap();
                let keys: Vec<String> = keys.iter().map(Stroke::unparse).collect();
                let key = (context.clone(), keys.join(" "));
                if let Some((action, mac)) = seen.get(&key) {
                    assert!(
                        action == &source.action || parse(mac) == parse(&source.keys),
                        "{}: {} ({}) and {} ({}) → {}",
                        context,
                        action,
                        mac,
                        source.action,
                        source.keys,
                        key.1
                    );
                }
                seen.insert(key, (source.action.clone(), source.keys.clone()));
            }
        }
    }
}
