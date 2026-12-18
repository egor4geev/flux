use flux_search::match_list;
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, Context, DismissEvent, FontWeight, SharedString, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::picker::{Picker, PickerDelegate, highlighted_text};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trn};
use crate::plugins::{PaletteCommand, PaletteToolWindow};
use crate::search::command_usage;
use crate::search::ui::command_palette::{
    Command, CommandPalette, LabelParts, PLUGIN_NAMESPACE, Row, Toggle, grouped_rows,
    humanize_action_name, keys_label, namespace_color, own_title, own_title_for, title_case,
};

/// Namespace chip column: command names line up in an even column.
const NAMESPACE_WIDTH: f32 = 108.;

impl CommandPalette {
    /// Call before moving focus into the palette. The plugins' commands and tool windows come
    /// translated from their hub.
    pub(in crate::search::ui::command_palette) fn new(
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
