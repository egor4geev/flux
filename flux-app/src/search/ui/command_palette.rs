//! Command palette (cmd-shift-p): all actions available where focus was, by name, and the commands
//! and tool windows of the running plugins.
//!
//! The list is built when the palette opens, before focus moves into the palette's input field:
//! gpui knows which actions are handled along the path from the focused element to the root. Making
//! a choice returns focus to where it was and dispatches the action there.
//!
//! The palette remembers what is chosen in it (part 10.4, [`crate::search::command_usage`]): with an empty
//! query the frequent and recent commands come first, under Recently Used; with a query, they rise
//! among matches of the same quality.

use std::collections::{HashMap, HashSet};

use flux_search::{FuzzyMatch, match_list};
use gpui::{
    Action, AnyElement, App, Context, DismissEvent, FocusHandle, FontWeight, Hsla, KeyBinding,
    Modifiers, SharedString, Window, actions, div, prelude::*, px,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::keymap::KeyOs;
use crate::base::picker::{Picker, PickerDelegate, highlighted_text};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf, trn};
use crate::plugins::{PaletteCommand, PaletteToolWindow};
use crate::search::command_usage;
use crate::workspace::Workspace;

/// Namespace chip column: command names line up in an even column.
const NAMESPACE_WIDTH: f32 = 108.;

actions!(command_palette, [Toggle]);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [KeyBinding::new("cmd-shift-p", Toggle, Some("Workspace"))],
    );
}

pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let plugins = workspace.plugins.read(cx);
    let plugin_commands = plugins.palette_commands(cx);
    let plugin_windows = plugins.palette_tool_windows();
    workspace.toggle_modal(window, cx, |window, cx| {
        let palette = CommandPalette::new(plugin_commands, plugin_windows, window, cx);
        Picker::new(palette, window, cx)
    });
}

struct Command {
    /// What the palette's memory knows it by ([`command_usage`]): the action's name, or the
    /// plugin's command or tool window.
    key: String,
    /// Full label, which fuzzy search matches against: "editor: move word left".
    label: String,
    /// Namespace length in characters (up to ": "): match positions are split between the chip and
    /// the name.
    namespace_chars: usize,
    /// English namespace («file tree»): it picks the color of the chip, whatever the language.
    namespace: String,
    /// Key binding in the system's notation, if there is one.
    keys: Option<SharedString>,
    action: Box<dyn Action>,
    /// A plugin grayed the command out: it is shown dimmed and doesn't run.
    enabled: bool,
}

/// A row of the list: a group's heading (with an empty query and something used), translated, or
/// a command.
enum Row {
    Heading(&'static str),
    Command(FuzzyMatch),
}

pub struct CommandPalette {
    /// Alphabetical by label.
    commands: Vec<Command>,
    rows: Vec<Row>,
    /// How much each command is used, by key, as of the palette's opening.
    usage: HashMap<String, f64>,
    /// If the query is empty, the footer shows the total number of commands; otherwise "N of M".
    query_empty: bool,
    /// Where focus was before opening: focus returns there, and the action is dispatched there.
    previous_focus: Option<FocusHandle>,
}

impl CommandPalette {
    /// Call before moving focus into the palette. The plugins' commands and tool windows come
    /// translated from their hub.
    fn new(
        plugin_commands: Vec<PaletteCommand>,
        plugin_windows: Vec<PaletteToolWindow>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let previous_focus = window.focused(cx);
        let mut commands: Vec<Command> = window
            .available_actions(cx)
            .into_iter()
            // The palette itself, and the launchpad's Claude icon (⌘Esc is "Toggle Claude").
            .filter(|action| {
                action.name() != Toggle.name()
                    && action.name() != crate::frame::launchpad::ToggleClaude.name()
                    && action.name() != crate::flows::view::Open.name()
            })
            .map(|action| {
                let keys = keys_label(action.as_ref(), previous_focus.as_ref(), window, cx);
                let humanized = humanize_action_name(action.name());
                let (namespace, title) = humanized.split_once(": ").unwrap_or(("", &humanized));
                // The chip and the title are looked up as «Editor» and «Move Word Left».
                let chip = if matches!(namespace, "claude" | "claude composer" | "claude panel") {
                    tr("Agents").to_string()
                } else if namespace == "flows" {
                    tr("Automations").to_string()
                } else {
                    tr(&title_case(namespace)).to_string()
                };
                let title = match own_title_for(action.name(), cx) {
                    Some(title) => title,
                    None => match own_title(action.name()) {
                        Some(title) => tr(title).to_string(),
                        None => tr(&title_case(title)).to_string(),
                    },
                };
                let label = if chip.is_empty() {
                    title
                } else {
                    format!("{chip}: {title}")
                };
                Command {
                    key: action.name().to_string(),
                    namespace_chars: chip.chars().count(),
                    namespace: namespace.to_string(),
                    label,
                    keys,
                    action,
                    enabled: true,
                }
            })
            .collect();
        let plugin_command =
            |key: String, category: String, title: String, action: Box<dyn Action>| Command {
                key,
                namespace_chars: category.chars().count(),
                label: format!("{category}: {title}"),
                namespace: PLUGIN_NAMESPACE.to_string(),
                keys: keys_label(action.as_ref(), previous_focus.as_ref(), window, cx),
                action,
                enabled: true,
            };
        for command in plugin_commands {
            let enabled = command.enabled;
            let key = format!(
                "plugin:{}/{}",
                command.action.plugin, command.action.command
            );
            let action = Box::new(command.action);
            commands.push(Command {
                enabled,
                ..plugin_command(key, command.category, command.title, action)
            });
        }
        for tool in plugin_windows {
            let key = format!(
                "plugin-window:{}/{}",
                tool.action.plugin, tool.action.window
            );
            commands.push(plugin_command(
                key,
                tool.category,
                tool.title,
                Box::new(tool.action),
            ));
        }
        commands.sort_by_cached_key(|command| command.label.to_lowercase());
        Self {
            commands,
            rows: Vec::new(),
            usage: command_usage::frecencies(cx),
            query_empty: true,
            previous_focus,
        }
    }

    /// How much command `index` is used.
    fn frecency(&self, index: usize) -> f64 {
        self.usage
            .get(&self.commands[index].key)
            .copied()
            .unwrap_or(0.)
    }

    /// The matches as rows: with an empty query, Recently Used (if anything is) over the other
    /// commands; with a query, the matches ranked with usage.
    fn rows(&self, query: &str) -> Vec<Row> {
        let matches = match_list(
            query,
            &self
                .commands
                .iter()
                .map(|command| command.label.as_str())
                .collect::<Vec<_>>(),
        );
        if !query.trim().is_empty() {
            let ranked = command_usage::rank_matches(matches, |index| self.frecency(index));
            return ranked.into_iter().map(Row::Command).collect();
        }
        // A grayed-out command doesn't run: it isn't offered on top.
        let recent = command_usage::recent(
            self.commands.len(),
            |index| {
                if self.commands[index].enabled {
                    self.frecency(index)
                } else {
                    0.
                }
            },
            command_usage::RECENT_LIMIT,
        );
        grouped_rows(matches, &recent)
    }

    /// The command rows: the shown commands, without the headings.
    fn shown(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| matches!(row, Row::Command(_)))
            .count()
    }
}

/// With an empty query: the `recent` commands (in that order) under Recently Used, then the rest
/// in the list's order under Other Commands; nothing used — the list as it is, without headings.
fn grouped_rows(all: Vec<FuzzyMatch>, recent: &[usize]) -> Vec<Row> {
    if recent.is_empty() {
        return all.into_iter().map(Row::Command).collect();
    }
    let on_top: HashSet<usize> = recent.iter().copied().collect();
    let mut rows = Vec::with_capacity(all.len() + 2);
    rows.push(Row::Heading(tr("Recently Used")));
    rows.extend(recent.iter().map(|&index| {
        Row::Command(FuzzyMatch {
            index,
            score: 0,
            positions: Vec::new(),
        })
    }));
    let rest: Vec<Row> = all
        .into_iter()
        .filter(|found| !on_top.contains(&found.index))
        .map(Row::Command)
        .collect();
    if !rest.is_empty() {
        rows.push(Row::Heading(tr("Other Commands")));
        rows.extend(rest);
    }
    rows
}

impl PickerDelegate for CommandPalette {
    fn placeholder(&self) -> SharedString {
        tr("Run a command…").into()
    }

    fn match_count(&self) -> usize {
        self.rows.len()
    }

    fn update_matches(&mut self, query: &str, _: &mut Window, _: &mut Context<Picker<Self>>) {
        self.rows = self.rows(query);
        self.query_empty = query.trim().is_empty();
    }

    fn selectable(&self, index: usize) -> bool {
        matches!(self.rows.get(index), Some(Row::Command(_)))
    }

    fn confirm(&mut self, index: usize, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(Row::Command(found)) = self.rows.get(index) else {
            return;
        };
        let command = &self.commands[found.index];
        if !command.enabled {
            return;
        }
        command_usage::record(&command.key, cx);
        let action = command.action.boxed_clone();
        // `dispatch_action` takes focus at the moment of the call, so restore focus to its place
        // first.
        if let Some(focus) = &self.previous_focus {
            window.focus(focus);
        }
        window.dispatch_action(action, cx);
        cx.emit(DismissEvent);
    }

    fn render_match(
        &mut self,
        index: usize,
        _selected: bool,
        _: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let found = match &self.rows[index] {
            Row::Command(found) => found,
            // As the plugins' pickers draw a group's heading.
            Row::Heading(heading) => {
                return div()
                    .size_full()
                    .flex()
                    .items_end()
                    .pb(px(5.))
                    .child(ui::section_label(*heading, ui).truncate())
                    .into_any_element();
            }
        };
        let command = &self.commands[found.index];
        let LabelParts {
            namespace,
            namespace_positions,
            title,
            title_positions,
        } = LabelParts::new(&command.label, command.namespace_chars, &found.positions);
        let chip = (!namespace.is_empty()).then(|| {
            let color = namespace_color(&command.namespace, &ui);
            div()
                .flex_none()
                .max_w_full()
                .h(px(20.))
                .px_1p5()
                .flex()
                .items_center()
                .rounded(px(RADIUS_SM))
                .bg(UiColors::tint(color, 0.15))
                .text_size(px(theme::TEXT_XS))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color)
                .whitespace_nowrap()
                .overflow_hidden()
                .child(highlighted_text(
                    namespace,
                    &namespace_positions,
                    ui.foreground,
                ))
        });
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .w(px(NAMESPACE_WIDTH))
                    .flex()
                    .children(chip),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .when(!command.enabled, |title| title.text_color(ui.dim))
                    .child(highlighted_text(
                        title,
                        &title_positions,
                        if command.enabled {
                            ui.match_text
                        } else {
                            ui.dim
                        },
                    )),
            )
            .children(command.keys.as_ref().map(|keys| ui::keys(keys, ui)))
            .into_any_element()
    }

    fn render_footer(&self, _: &mut Window, _: &mut Context<Picker<Self>>) -> Option<AnyElement> {
        let total = self.commands.len();
        let text = if self.query_empty {
            trn(total, "{n} command", "{n} commands")
        } else {
            let shown = self.shown();
            format!(
                "{shown} {}",
                trn(total, "of {n} command", "of {n} commands")
            )
        };
        Some(text.into_any_element())
    }

    fn empty_message(&self) -> SharedString {
        tr("No matching commands").into()
    }

    fn confirm_label(&self) -> &'static str {
        tr("run")
    }
}

/// The chip's namespace of the plugins' commands: one color for all of them.
const PLUGIN_NAMESPACE: &str = "plugin";

/// The first key binding of an action where focus was, in the system's notation. Our primary
/// binding is registered first, with the alternates (`home` for cmd-left, `shift-backspace` for
/// backspace) after it. Without a focus, the window's own keys ([`ui::action_binding`]).
fn keys_label(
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

/// A label split into the namespace (chip) and the name; match positions are in characters of each
/// part.
#[derive(Debug, PartialEq, Eq)]
struct LabelParts {
    namespace: String,
    namespace_positions: Vec<usize>,
    title: String,
    title_positions: Vec<usize>,
}

impl LabelParts {
    /// `label` is "namespace: name"; `namespace_chars` is the namespace length (0 if there is
    /// none); `positions` are the label characters that matched the query.
    fn new(label: &str, namespace_chars: usize, positions: &[usize]) -> Self {
        let title_start = if namespace_chars == 0 {
            0
        } else {
            namespace_chars + 2
        };
        let namespace = label.chars().take(namespace_chars).collect();
        let title = label.chars().skip(title_start).collect();
        Self {
            namespace,
            namespace_positions: positions
                .iter()
                .copied()
                .filter(|&p| p < namespace_chars)
                .collect(),
            title,
            title_positions: positions
                .iter()
                .filter_map(|&p| p.checked_sub(title_start))
                .collect(),
        }
    }
}

/// Chip color: each area of the app has its own shade.
fn namespace_color(namespace: &str, ui: &UiColors) -> Hsla {
    match namespace {
        "editor" => ui.blue,
        "workspace" => ui.violet,
        "file tree" => ui.green,
        "find bar" => ui.amber,
        "project search" => ui.orange,
        "command palette" | "file finder" | "go to line" | "picker" => ui.teal,
        PLUGIN_NAMESPACE | "plugins" => ui.pink,
        "claude" | "claude composer" | "claude panel" => ui.orange,
        "flows" => ui.indigo,
        _ => ui.indigo,
    }
}

/// Dynamic palette titles that follow the active default agent (part 3 — Multi-Agent UI).
fn own_title_for(action: &str, cx: &App) -> Option<String> {
    let default_name = crate::base::agent_registry::default_agent_name(cx);
    match action {
        "claude::ToggleClaude" => Some(tr("Open Agents").to_string()),
        "flows::Toggle" => Some(tr("Automations").to_string()),
        "claude::OpenSettings" => Some(tr("Agents Settings…").to_string()),
        "claude::AddSelectionToClaude" => Some(match &default_name {
            Some(name) => trf("Send Selection to {0}", &[&name]),
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::ExplainWithClaude" => Some(match &default_name {
            Some(name) => {
                crate::agents::actions::label_for(crate::agents::actions::Ask::Explain, name)
            }
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::FixWithClaude" => Some(match &default_name {
            Some(name) => crate::agents::actions::label_for(crate::agents::actions::Ask::Fix, name),
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::FindProblemsWithClaude" => Some(match &default_name {
            Some(name) => {
                crate::agents::actions::label_for(crate::agents::actions::Ask::FindProblems, name)
            }
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::WriteTestsWithClaude" => Some(match &default_name {
            Some(name) => {
                crate::agents::actions::label_for(crate::agents::actions::Ask::WriteTests, name)
            }
            None => tr("Connect an agent…").to_string(),
        }),
        "claude::DocumentWithClaude" => Some(match &default_name {
            Some(name) => {
                crate::agents::actions::label_for(crate::agents::actions::Ask::Document, name)
            }
            None => tr("Connect an agent…").to_string(),
        }),
        _ => None,
    }
}

/// A command whose title isn't its action's name: as JetBrains IDEs call it, or as the menu bar
/// does (the Help menu, part 10.6).
fn own_title(action: &str) -> Option<&'static str> {
    match action {
        "editor::ToggleSoftWrap" => Some("Soft-Wrap"),
        "help::ReportBug" => Some("Report a Bug…"),
        "help::SuggestFeature" => Some("Suggest a Feature…"),
        "help::AskQuestion" => Some("Ask a Question…"),
        "help::ShowLog" => Some("Show Log in Finder"),
        "help::ShowMemoryReport" => Some("Memory Report"),
        "help::OpenGuide" => Some("Welcome Guide"),
        "help::ShowShortcuts" => Some("Keyboard Shortcuts"),
        "help::ShowWhatsNew" => Some("What's New"),
        "updates::CheckForUpdates" => Some("Check for Updates…"),
        _ => None,
    }
}

/// "move word left" → "Move Word Left". The length in characters doesn't change, so match positions
/// stay valid (a letter that would expand when uppercased is left as is).
fn title_case(text: &str) -> String {
    let mut title = String::with_capacity(text.len());
    let mut word_start = true;
    for c in text.chars() {
        let mut upper = c.to_uppercase();
        match (word_start, upper.next(), upper.next()) {
            (true, Some(single), None) => title.push(single),
            _ => title.push(c),
        }
        word_start = c == ' ';
    }
    title
}

/// `editor::MoveWordLeft` → "editor: move word left", `command_palette::Toggle` → "command palette:
/// toggle": the namespace, a colon, then the words from the CamelCase name.
pub fn humanize_action_name(name: &str) -> String {
    let (namespace, action) = name.rsplit_once("::").unwrap_or(("", name));
    let mut label = namespace.replace("::", " ").replace('_', " ");
    if !label.is_empty() {
        label.push_str(": ");
    }
    let chars: Vec<char> = action.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' {
            label.push(' ');
            continue;
        }
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1).copied();
        // Word boundary: "moveWord", "move2Word", the end of an acronym as in "HTMLParser".
        let boundary = c.is_uppercase()
            && prev.is_some_and(|p| {
                p.is_lowercase()
                    || p.is_ascii_digit()
                    || (p.is_uppercase() && next.is_some_and(char::is_lowercase))
            });
        if boundary && !label.ends_with(' ') {
            label.push(' ');
        }
        label.extend(c.to_lowercase());
    }
    label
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

    #[test]
    fn action_names_become_words() {
        assert_eq!(
            humanize_action_name("editor::MoveWordLeft"),
            "editor: move word left"
        );
        assert_eq!(
            humanize_action_name("workspace::NewFile"),
            "workspace: new file"
        );
        assert_eq!(
            humanize_action_name("command_palette::Toggle"),
            "command palette: toggle"
        );
        assert_eq!(humanize_action_name("editor::PageUp"), "editor: page up");
        assert_eq!(humanize_action_name("a::HTMLParser"), "a: html parser");
        assert_eq!(humanize_action_name("a::b::SaveAs"), "a b: save as");
        assert_eq!(humanize_action_name("Quit"), "quit");
        assert_eq!(humanize_action_name("x::Utf16Range"), "x: utf16 range");
    }

    #[test]
    fn titles_are_capitalized_word_by_word() {
        assert_eq!(title_case("move word left"), "Move Word Left");
        assert_eq!(title_case("file tree"), "File Tree");
        assert_eq!(title_case("utf16 range"), "Utf16 Range");
        assert_eq!(title_case(""), "");
        // ß uppercases to "SS", which would change the length, so the letter is left as is.
        assert_eq!(title_case("ßa b"), "ßa B");
    }

    #[test]
    fn match_positions_split_between_chip_and_title() {
        // "editor: move left": 0–5 is "editor", 6–7 is ": ", from 8 on is "move left".
        let parts = LabelParts::new("editor: move left", 6, &[0, 1, 7, 8, 13]);
        assert_eq!(parts.namespace, "editor");
        assert_eq!(parts.namespace_positions, [0, 1]);
        assert_eq!(parts.title, "move left");
        assert_eq!(parts.title_positions, [0, 5]);
        // Without a namespace, everything is the name.
        let parts = LabelParts::new("quit", 0, &[0, 3]);
        assert_eq!(parts.namespace, "");
        assert_eq!(parts.title, "quit");
        assert_eq!(parts.title_positions, [0, 3]);
    }

    /// Rows as text: "# Heading", or the command's index.
    fn rows_text(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Heading(heading) => format!("# {heading}"),
                Row::Command(found) => found.index.to_string(),
            })
            .collect()
    }

    fn all(count: usize) -> Vec<FuzzyMatch> {
        flux_search::match_list("", &vec!["x"; count])
    }

    #[test]
    fn recently_used_come_first_and_only_once() {
        // Nothing used: the list as it is, without headings.
        assert_eq!(rows_text(&grouped_rows(all(3), &[])), ["0", "1", "2"]);
        // The used ones on top in their order, the rest below without them.
        assert_eq!(
            rows_text(&grouped_rows(all(5), &[3, 0])),
            [
                "# Recently Used",
                "3",
                "0",
                "# Other Commands",
                "1",
                "2",
                "4"
            ]
        );
        // Everything used: no empty group below.
        assert_eq!(
            rows_text(&grouped_rows(all(2), &[1, 0])),
            ["# Recently Used", "1", "0"]
        );
    }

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
