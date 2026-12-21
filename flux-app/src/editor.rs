//! The text editor, from the document view, layout and highlighting to navigation, language servers and Git
//! annotations. Also includes the Markdown preview, the diff and merge views, and the editor settings.
//!
//! By layers: what other domains get (`api`), the actions with fields (`actions`), state and decisions without a
//! window (`model`), the views and elements (`ui`), and hover requests, navigation paths, a merged file's path, code
//! actions' edits of files, the files the language servers watch, a file's modification time, the sizes of a
//! Markdown file's pictures, a compared file's path and working copy, installing a language server, a rename's
//! edits of files that aren't open and the scenarios' scrollbar setting (`services`).

/// The language servers' actions with fields: Configure, Restart, Stop and Show Log of a server.
pub(crate) mod actions;
/// The events of an editor, the diff, merge and servers, a comparison's sides, plugin proposals, places, problem files.
pub(crate) mod api;
/// State and decisions: blame labels and lines, code action rows, completion items, their filter and accepting,
/// diagnostics, the diff's texts, blocks and lines, highlighting, hover targets and documentation, locations, the
/// Markdown preview's document, the merge's blocks and texts, navigation, a rename's edits in texts, the scrollbar's
/// marks and thumbs, the editor view's scroll, glide, matches and status, soft wrap, the language servers.
mod model {
    pub(crate) mod blame;
    pub(crate) mod code_actions;
    pub(crate) mod completion;
    pub(crate) mod diagnostics;
    pub(crate) mod diff;
    pub(crate) mod highlighter;
    pub(crate) mod hover;
    pub(crate) mod locations;
    pub(crate) mod repository;
    pub(crate) mod lsp {
        pub(crate) mod settings;
        pub(crate) mod store;
    }
    pub(crate) mod markdown_preview;
    pub(crate) mod merge;
    pub(crate) mod navigation;
    pub(crate) mod rename;
    pub(crate) mod scrollbar;
    pub(crate) mod view;
    pub(crate) mod wrap;
}
/// Views and elements: the editor and its drawing, annotations, navigation, popups, gutters, diff, merge, Markdown preview,
/// settings page, the language servers' status item.
mod ui {
    pub(crate) mod blame;
    pub(crate) mod code_actions;
    pub(crate) mod completion;
    pub(crate) mod diff;
    pub(crate) mod editor_menu;
    pub(crate) mod element;
    pub(crate) mod find_bar;
    pub(crate) mod git_gutter;
    pub(crate) mod go_to_line;
    pub(crate) mod hover;
    pub(crate) mod popup;
    pub(crate) mod lsp {
        pub(crate) mod status;
        pub(crate) mod store;
    }
    pub(crate) mod markdown_preview;
    pub(crate) mod merge;
    pub(crate) mod navigation;
    pub(crate) mod rename;
    pub(crate) mod scrollbar;
    pub(crate) mod settings_page;
    pub(crate) mod view;
}
/// The disk (navigation paths, a merged file's path, the files the language servers watch, code actions' edits of
/// files, a file's modification time, the sizes of a Markdown file's pictures, a compared file's path and working
/// copy, a rename's edits of files that aren't open), hover requests to those servers, installing a server, and the
/// scenarios' scrollbar setting.
mod services {
    pub(crate) mod code_actions;
    pub(crate) mod diff;
    pub(crate) mod hover;
    pub(crate) mod lsp {
        pub(crate) mod store;
        pub(crate) mod watch;
    }
    pub(crate) mod markdown_preview;
    pub(crate) mod merge;
    pub(crate) mod navigation;
    pub(crate) mod rename;
    #[cfg(feature = "scenario")]
    pub(crate) mod scrollbar;
    pub(crate) mod view;
}

/// Git annotations and the history of the selected lines.
pub(crate) mod blame {
    pub(crate) use super::model::blame::date;
    pub(crate) use super::ui::blame::{
        BlameState, CloseAnnotations, actions, head_moved, mouse_down, mouse_moved, path_changed,
        render, secondary_click, selection_history, text_changed, toggle,
    };
}

/// ⌥↵ context actions: the rows and their order, the popup at the caret, the edits applied on disk.
pub(crate) mod code_actions {
    pub(crate) use super::model::code_actions::resolves_code_actions;
    pub(crate) use super::services::code_actions::apply_on_disk;
    pub(crate) use super::ui::code_actions::{
        ContextActions, ShowContextActions, actions, build_popup, init, render,
    };
}

/// Code completion: the menu at the cursor, its sessions and keys, the items filtered and accepted.
pub(crate) mod completion {
    pub(crate) use super::ui::completion::{
        CompletionMenu, actions, extend_key_context, init, render, text_changed, typed,
    };
}

/// The editor's scrollbar: the lane with the document's marks, the thumbs, the problems widget.
pub(crate) mod scrollbar {
    pub(crate) use super::ui::scrollbar::{ScrollbarState, init, lane_width, render};
}

/// The Markdown preview: the document parsed into blocks, the preview beside or instead of the text, its layouts.
pub(crate) mod markdown_preview {
    pub(crate) use super::ui::markdown_preview::{
        MarkdownState, init, layout, layout_actions, render_preview_only, render_with_text,
        text_changed, theme_changed,
    };
}

/// The merge tool: a conflicted file's three versions in a tab.
pub(crate) mod merge_view {
    pub(crate) use super::ui::merge::{MergeView, MergeViewEvent, init};
}

/// The hover popup and links under the pointer.
pub(crate) mod hover {
    pub(crate) use super::ui::hover::{
        HoverState, actions, extend_key_context, init, mouse_moved, plugin_link_at, render,
        show_problem, text_changed,
    };
}

/// Language servers in a project window, from their configuration and lifetime in `LspStore` to the status bar,
/// the servers popup and the files each server watches.
pub(crate) mod lsp {
    pub(crate) use super::model::lsp::settings;
    pub(crate) use super::model::lsp::store::*;
    pub(crate) use super::services::lsp::watch;
    pub(crate) use super::ui::lsp::status;
    pub(crate) use super::ui::lsp::store::status_item;
}

/// Navigation and refactoring through the language server: go to definition (cmd-b, cmd-click),
/// find usages (alt-f7), reformat (cmd-alt-l), rename (shift-f6), and back / forward along the
/// jumps (cmd-[ / cmd-]). Handled at the Workspace level: results may be in other files.
pub(crate) mod navigation {
    pub(crate) use super::model::navigation::{
        NavState, Place, Request, apply_formatting, classify_error, current_place, error_message,
        is_at_cursor, server_edits, supported, symbol_at, word_at,
    };
    pub(crate) use super::services::navigation::canonical;
    pub(crate) use super::ui::navigation::{
        FindUsages, GoToDefinition, NavigateBack, NavigateForward, ReformatCode, RenameSymbol,
        cmd_click, init,
    };
}

/// Rename (shift-f6): the field under the symbol, the server's edits applied in texts and on disk.
pub(crate) mod rename {
    pub(crate) use super::model::rename::{difference, document_edits};
    pub(crate) use super::services::rename::apply_to_file;
    pub(crate) use super::ui::rename::{RenameField, group_by_file, init, prepare_target, summary};
}

pub(crate) use model::view::{Autoscroll, Glide};
pub(crate) use model::{diagnostics, highlighter, locations, wrap};
pub(crate) use services::view::file_mtime;
pub(crate) use ui::view::*;
pub(crate) use ui::{
    diff as diff_view, element, git_gutter, go_to_line, settings_page as settings,
};

pub(crate) use ui::{editor_menu, find_bar, popup};

pub(crate) use model::repository;
