//! The text editor, from the document view, layout and highlighting to navigation, language servers and Git
//! annotations. Also includes the Markdown preview, the diff and merge views, and the editor settings.
//!
//! By layers: what other domains get (`api`), the actions with fields (`actions`), state and decisions without a
//! window (`model`), the views and elements (`ui`), and hover requests, navigation paths, a merged file's path, code
//! actions' edits of files, the files the language servers watch, a file's modification time, the sizes of a
//! Markdown file's pictures, a compared file's path and working copy, installing a language server, a rename's
//! edits of files that aren't open and the scenarios' scrollbar setting (`services`).

/// The language servers' actions with fields: Configure, Restart, Stop and Show Log of a server.
pub mod actions;
/// The events of an editor, the diff, merge and servers, a comparison's sides, plugin proposals, places, problem files.
pub mod api;
/// State and decisions: blame labels and lines, where breakpoints go with an edit, code action rows, completion items, their filter and accepting,
/// diagnostics, the diff's texts, blocks and lines, highlighting, hover targets and documentation, locations, the
/// Markdown preview's document, the merge's blocks and texts, a function's variables, navigation, a rename's edits in texts, the scrollbar's
/// marks and thumbs, the editor view's scroll, glide, matches and status, soft wrap, the language servers.
mod model {
    pub mod blame;
    pub mod breakpoints;
    pub mod code_actions;
    pub mod comment;
    pub mod completion;
    pub mod diagnostics;
    pub mod diff;
    pub mod highlighter;
    pub mod hover;
    pub mod locations;
    pub mod repository;
    pub mod lsp {
        pub mod settings;
        pub mod store;
    }
    pub mod markdown_preview;
    pub mod merge;
    pub mod named_variables;
    pub mod navigation;
    pub mod pairs;
    pub mod problems;
    pub mod rename;
    pub mod scrollbar;
    pub mod tag_close;
    pub mod view;
    pub mod wrap;
}
/// Views and elements: the editor and its drawing, annotations, navigation, popups, gutters, diff, merge, Markdown preview,
/// settings page, the language servers' status item.
mod ui {
    pub mod blame;
    pub mod breakpoints;
    pub mod code_actions;
    pub mod completion;
    pub mod diff;
    pub mod dragged_tab;
    pub mod editor_menu;
    pub mod element;
    pub mod find_bar;
    pub mod git_gutter;
    pub mod go_to_line;
    pub mod gutter_marks;
    pub mod hover;
    pub mod popup;
    pub mod problems;
    pub mod lsp {
        pub mod status;
        pub mod store;
    }
    pub mod markdown_preview;
    pub mod merge;
    pub mod navigation;
    pub mod rename;
    pub mod scrollbar;
    pub mod settings_page;
    pub mod usages;
    pub mod view;
}
/// The disk (navigation paths, a merged file's path, the files the language servers watch, code actions' edits of
/// files, a file's modification time, the sizes of a Markdown file's pictures, a compared file's path and working
/// copy, a rename's edits of files that aren't open), hover requests to those servers, installing a server, and the
/// scenarios' scrollbar setting.
mod services {
    pub mod code_actions;
    pub mod diff;
    pub mod hover;
    pub mod lsp {
        pub mod store;
        pub mod watch;
    }
    pub mod markdown_preview;
    pub mod merge;
    pub mod navigation;
    pub mod rename;
    #[cfg(feature = "scenario")]
    pub mod scrollbar;
    pub mod view;
}

/// Git annotations and the history of the selected lines.
pub mod blame {
    pub use super::model::blame::date;
    pub use super::ui::blame::{
        BlameState, CloseAnnotations, actions, head_moved, mouse_down, mouse_moved, path_changed,
        render, secondary_click, selection_history, text_changed, toggle,
    };
}

/// ⌥↵ context actions: the rows and their order, the popup at the caret, the edits applied on disk.
pub mod code_actions {
    pub use super::model::code_actions::resolves_code_actions;
    pub use super::services::code_actions::apply_on_disk;
    pub use super::ui::code_actions::{
        ContextActions, ShowContextActions, actions, build_popup, bulb, init,
    };
}

/// Breakpoints in the gutter, the line where the program stands, the values after lines.
pub mod breakpoints {
    pub use super::ui::breakpoints::sign;
}

/// Code completion: the menu at the cursor, its sessions and keys, the items filtered and accepted.
pub mod completion {
    pub use super::ui::completion::{
        CompletionMenu, actions, extend_key_context, init, render, text_changed, typed,
    };
}

/// The editor's scrollbar: the lane with the document's marks, the thumbs, the problems widget.
pub mod scrollbar {
    pub use super::ui::scrollbar::{ScrollbarState, init, lane_width, render};
}

/// The Markdown preview: the document parsed into blocks, the preview beside or instead of the text, its layouts.
pub mod markdown_preview {
    pub use super::ui::markdown_preview::{
        MarkdownState, init, layout, layout_actions, layout_switch, render_preview_only,
        render_with_text, text_changed, theme_changed,
    };
}

/// The merge tool: a conflicted file's three versions in a window over the workspace.
pub mod merge_view {
    pub use super::model::merge::{side_labels, side_names};
    pub use super::ui::merge::{MergeView, MergeViewEvent, init};
}

/// The hover popup and links under the pointer.
pub mod hover {
    pub use super::ui::hover::{
        HoverState, actions, extend_key_context, init, mouse_moved, plugin_link_at, render,
        show_problem, text_changed,
    };
}

/// Language servers in a project window, from their configuration and lifetime in `LspStore` to the status bar,
/// the servers popup and the files each server watches.
pub mod lsp {
    pub use super::model::lsp::settings;
    pub use super::model::lsp::store::*;
    pub use super::services::lsp::watch;
    pub use super::ui::lsp::status;
    pub use super::ui::lsp::store::{status_item, stopped_strip};
}

/// Navigation and refactoring through the language server: go to definition (cmd-b, cmd-click),
/// find usages (alt-f7), reformat (cmd-alt-l), rename (shift-f6), and back / forward along the
/// jumps (cmd-[ / cmd-]). Handled at the Workspace level: results may be in other files.
pub mod navigation {
    pub use super::model::navigation::{
        NavState, Place, Request, apply_formatting, classify_error, current_place, error_message,
        is_at_cursor, server_edits, supported, symbol_at, word_at,
    };
    pub use super::services::navigation::canonical;
    pub use super::ui::navigation::{
        FindUsages, GoToDefinition, NavigateBack, NavigateForward, ReformatCode, RenameSymbol,
        cmd_click, init,
    };
}

/// The Problems panel: the project's problems by file, under the editor.
pub mod problems {
    pub use super::ui::problems::{ProblemsPanel, init};
}

/// Rename (shift-f6): the field under the symbol, the server's edits applied in texts and on disk.
pub mod rename {
    pub use super::model::rename::{difference, document_edits};
    pub use super::services::rename::apply_to_file;
    pub use super::ui::rename::{RenameField, group_by_file, init, prepare_target, summary};
}

pub use model::view::{Autoscroll, Glide};
pub use model::{comment, diagnostics, highlighter, locations, pairs, tag_close, wrap};
pub use services::view::file_mtime;
pub use ui::dragged_tab::DraggedEditorTab;
pub use ui::view::*;
pub use ui::{diff as diff_view, element, git_gutter, go_to_line, settings_page as settings};

pub use ui::{editor_menu, find_bar, popup, usages};

pub use model::repository;
