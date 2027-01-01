//! What Settings → Editor changes.

use std::collections::BTreeSet;

use gpui::{App, SharedString};
use serde_json::Value;

use crate::wrap;
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::params::{Choice, Control, Param};
use flux_base::settings::{self, EditorSettings, MarkdownLayout, Settings};

/// The files that wrap: their field takes the whole width.
pub(in crate::ui::settings_page) const MASKS: &str = "editor.soft_wrap.files";

/// The additional indents offered, in spaces.
const EXTRA_INDENTS: [u32; 4] = [0, 2, 4, 8];

pub fn init(_cx: &mut App) {}

/// Changes the editor settings, saves them, and redraws the windows: their editors wrap as the
/// settings say now.
fn change(cx: &mut App, change: impl FnOnce(&mut EditorSettings)) {
    settings::update_editor(cx, change);
    cx.refresh_windows();
}

/// The parameters of the page as they are now.
pub fn params(cx: &App) -> Vec<Param> {
    let current = settings::editor(cx);
    let mut params = vec![typing(&current)];
    params.extend(soft_wraps(&current));
    params.push(debug_values(&current));
    params.extend([markdown(cx), terminal(cx), suggestions(cx)]);
    params
}

fn typing(current: &EditorSettings) -> Param {
    let default = EditorSettings::default();
    Param::switch(
        "editor.close_brackets_and_quotes",
        tr("Close brackets and quotes"),
        current.close_brackets_and_quotes,
        default.close_brackets_and_quotes,
        |on, _, cx| change(cx, |editor| editor.close_brackets_and_quotes = on),
    )
    .heading(tr("Typing"))
    .hint(tr(
        "Inserts the matching bracket or quote while typing, wraps a selection, and removes empty pairs with Backspace.",
    ))
    .words(tr("auto close pairs parentheses brackets quotes"))
}

fn debug_values(current: &EditorSettings) -> Param {
    Param::switch(
        "editor.debug_values",
        tr("Variable values in the code while debugging"),
        current.debug_values,
        EditorSettings::default().debug_values,
        |on, _, cx| change(cx, |editor| editor.debug_values = on),
    )
    .heading(tr("Debugging"))
    .hint(tr(
        "While the program is paused, the lines of its function show what their variables hold.",
    ))
    .words(tr("debugger inline values breakpoint"))
}

fn soft_wraps(current: &EditorSettings) -> Vec<Param> {
    let default = EditorSettings::default();
    let steps = EXTRA_INDENTS.map(|spaces| Choice::new(spaces, spaces.to_string()));
    let params = [
        Param::new(
            MASKS,
            tr("Soft-wrap these files"),
            Control::Text {
                placeholder: "*.md; *.txt".into(),
                code: true,
            },
            wrap::masks_text(&current.soft_wrap_files),
            wrap::masks_text(&default.soft_wrap_files),
            |value, _, cx| {
                let masks = wrap::parse_masks(value.as_str().unwrap_or_default());
                change(cx, |editor| editor.soft_wrap_files = masks);
            },
        )
        .hint(tr(
            "Masks of file names, separated with semicolons: *.md, README.*. In other files long lines scroll.",
        )),
        Param::switch(
            "editor.soft_wrap.indent",
            tr("Keep the line’s indent in its wrapped parts"),
            current.soft_wrap_indent,
            default.soft_wrap_indent,
            |on, _, cx| change(cx, |editor| editor.soft_wrap_indent = on),
        )
        .hint(tr(
            "The wrapped part of a line starts under the line’s text, not at the edge.",
        )),
        Param::new(
            "editor.soft_wrap.extra_indent",
            tr("Additional indent, in spaces"),
            Control::Segments(steps.to_vec()),
            current.soft_wrap_extra_indent,
            default.soft_wrap_extra_indent,
            |value, _, cx| {
                let spaces = value.as_u64().and_then(|spaces| spaces.try_into().ok());
                if let Some(spaces) = spaces {
                    change(cx, |editor| editor.soft_wrap_extra_indent = spaces);
                }
            },
        )
        .enabled(current.soft_wrap_indent),
        Param::switch(
            "editor.soft_wrap.signs_current_line_only",
            tr("Wrap signs only in the current line"),
            current.soft_wrap_signs_current_line_only,
            default.soft_wrap_signs_current_line_only,
            |on, _, cx| change(cx, |editor| editor.soft_wrap_signs_current_line_only = on),
        )
        .hint(tr(
            "⤶ marks where a line wraps and ⤷ where it goes on. Off: on every wrapped line.",
        )),
    ];
    params
        .map(|param| {
            param
                .heading(tr("Soft Wraps"))
                .words(tr("soft wrap long lines masks"))
        })
        .to_vec()
}

fn markdown(cx: &App) -> Param {
    let layouts = [
        (MarkdownLayout::Editor, tr("Editor"), IconName::LayoutEditor),
        (
            MarkdownLayout::Split,
            tr("Side by side"),
            IconName::LayoutSplit,
        ),
        (
            MarkdownLayout::Preview,
            tr("Preview"),
            IconName::LayoutPreview,
        ),
    ];
    let choices = layouts.map(|(layout, name, icon)| Choice::new(layout.key(), name).icon(icon));
    Param::new(
        "markdown.layout",
        tr("Markdown layout"),
        Control::Segments(choices.to_vec()),
        settings::markdown_layout(cx).key(),
        MarkdownLayout::default().key(),
        |value, _, cx| {
            if let Some(layout) = value.as_str().and_then(MarkdownLayout::from_key) {
                settings::set_markdown_layout(layout, cx);
            }
        },
    )
    .heading("Markdown")
    .hint(tr("How .md files open. Flux remembers the last choice."))
    .words(tr("preview side by side"))
}

fn terminal(cx: &App) -> Param {
    Param::switch(
        "terminal.confirm_terminate",
        tr("Ask before closing a terminal"),
        settings::confirm_terminate(cx),
        true,
        |on, _, cx| settings::set_confirm_terminate(on, cx),
    )
    .heading(tr("Terminal"))
    .hint(tr("When a command is still running in it."))
    .words(tr("console process"))
}

fn suggestions(cx: &App) -> Param {
    let ignored: Vec<String> = cx
        .try_global::<Settings>()
        .map(|settings| settings.ignored_suggestions.iter().cloned().collect())
        .unwrap_or_default();
    Param::new(
        "plugins.ignored_suggestions",
        tr("Don’t suggest plugins for these files"),
        Control::List {
            placeholder: SharedString::new_static("*.csv"),
        },
        ignored,
        Vec::<String>::new(),
        |value, _, cx| {
            let ignored: BTreeSet<String> = value
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect();
            settings::set_ignored_suggestions(ignored, cx);
        },
    )
    .heading(tr("Plugin suggestions"))
    .hint(tr(
        "The file types you chose “Ignore Extension” for come here.",
    ))
    .words(tr("ignore extension"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_base::params::Query;

    #[test]
    fn close_brackets_and_quotes_param_defaults_tracks_changes_and_matches_search() {
        let default = EditorSettings::default();
        assert!(default.close_brackets_and_quotes);
        let untouched = typing(&default);
        assert_eq!(untouched.id.as_ref(), "editor.close_brackets_and_quotes");
        assert!(!untouched.changed());
        assert!(untouched.score(&Query::new("brackets"), "Editor") > 0);
        assert!(untouched.score(&Query::new("quotes"), "Editor") > 0);
        assert!(untouched.score(&Query::new("pairs"), "Editor") > 0);

        let off = EditorSettings {
            close_brackets_and_quotes: false,
            ..default
        };
        let modified = typing(&off);
        assert!(modified.changed());
    }
}
