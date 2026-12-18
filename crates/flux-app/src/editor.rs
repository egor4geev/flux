//! The text editor, from the document view, layout and highlighting to navigation, language servers and Git
//! annotations. Also includes the Markdown preview, the diff and merge views, and the editor settings.

pub(crate) mod blame;
pub(crate) mod code_actions;
pub(crate) mod completion;
pub(crate) mod diagnostics;
pub(crate) mod diff_view;
pub(crate) mod settings;

pub(crate) mod element;
pub(crate) mod git_gutter;
pub(crate) mod go_to_line;
pub(crate) mod highlighter;
pub(crate) mod hover;
pub(crate) mod locations;
pub(crate) mod lsp;
pub(crate) mod markdown_preview;
pub(crate) mod merge_view;
pub(crate) mod navigation;
pub(crate) mod rename;
pub(crate) mod scrollbar;
pub(crate) mod wrap;

pub(crate) mod view;

pub(crate) use view::*;
