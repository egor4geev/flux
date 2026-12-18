//! The Markdown preview (part 10.4): a Markdown file opens as its text, its text and the rendered
//! preview side by side, or the preview, as the Markdown editor of JetBrains IDEs — three buttons
//! at the top right of the editor and the palette's Markdown: Editor Only / Editor And Preview /
//! Preview Only. The layout chosen last is the default of the next Markdown file
//! (`settings.json`: `markdown.layout`).
//!
//! The preview lives in the [`Editor`] of the file (its `markdown` state): the tab stays a regular
//! editor tab (saving, the dirty dot, closing) whatever the layout. The document is parsed by its
//! own block parser ([`parse_document`], on the helpers of [`crate::base::markdown`]): every block knows
//! its source lines, so the preview follows the editor's scroll — the block at the editor's top
//! line goes to the top of the preview. What READMEs use renders: headings with anchors, lists and
//! task lists, quotes and GitHub alerts (`> [!NOTE]`), code blocks with highlighting, tables,
//! images (local files; a picture from the web shows as its description), centered HTML blocks
//! (`<div align="center">`), `<kbd>`. An edit re-parses after a short pause, off the UI thread;
//! only the blocks that changed are measured again.
//!
//! Links: a web link opens in the browser, a file of the project in Flux (relative to the
//! document), `#anchor` scrolls the preview to its heading. A task's box toggles `[ ]` / `[x]` in
//! the text.
//!
//! [`Editor`]: crate::editor::Editor

/// The enums, one per file.
mod enums {
    pub(super) mod alert_kind;
    pub(super) mod destination;
    pub(super) mod dimension;
    pub(super) mod jump;
    pub(super) mod kind;
    pub(super) mod marker;
    pub(super) mod open;
    pub(super) mod scroll_how;
    pub(super) mod target;
}
/// The structs, one per file.
mod structs {
    pub(super) mod doc_block;
    pub(super) mod document;
    pub(super) mod image;
    pub(super) mod list_glide;
    pub(super) mod markdown_state;
    pub(super) mod parser;
    pub(super) mod render_context;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod alert_kind;
    pub(super) mod anchors;
    pub(super) mod background_work;
    pub(super) mod block_rendering;
    pub(super) mod dimension;
    pub(super) mod document_parsing;
    pub(super) mod link_resolution;
    pub(super) mod markdown_state;
    pub(super) mod parser;
    pub(super) mod pictures;
    pub(super) mod preview_keys;
    pub(super) mod preview_rendering;
    pub(super) mod preview_state;
    pub(super) mod render_context;
    pub(super) mod scroll_sync;
    pub(super) mod scrolling;
    pub(super) mod task_boxes;
}

pub use enums::alert_kind::AlertKind;
pub use enums::destination::Destination;
pub use enums::dimension::Dimension;
pub use enums::kind::Kind;
pub use enums::marker::Marker;
pub use implementations::document_parsing::parse_document;
pub use implementations::link_resolution::resolve;
#[cfg(test)]
pub use implementations::pictures::picture_box;
pub use implementations::preview_keys::EditorAndPreview;
pub use implementations::preview_keys::EditorOnly;
pub use implementations::preview_keys::PreviewOnly;
pub use implementations::preview_keys::ScrollDown;
pub use implementations::preview_keys::ScrollPageDown;
pub use implementations::preview_keys::ScrollPageUp;
pub use implementations::preview_keys::ScrollToBottom;
pub use implementations::preview_keys::ScrollToTop;
pub use implementations::preview_keys::ScrollUp;
pub use implementations::preview_keys::init;
pub use implementations::preview_keys::is_markdown;
pub(crate) use implementations::preview_rendering::render_preview_only;
pub(crate) use implementations::preview_rendering::render_with_text;
pub(crate) use implementations::preview_state::layout;
pub(crate) use implementations::preview_state::layout_actions;
pub(crate) use implementations::preview_state::set_layout;
pub(crate) use implementations::preview_state::text_changed;
pub(crate) use implementations::preview_state::theme_changed;
pub use implementations::scroll_sync::block_at_line;
pub use structs::doc_block::DocBlock;
pub use structs::document::Doc;
pub use structs::image::Image;
pub use structs::markdown_state::MarkdownState;

use enums::jump::Jump;
use enums::open::Open;
use enums::scroll_how::ScrollHow;
use enums::target::Target;
use implementations::anchors::{anchors, assign_anchors};
use implementations::background_work::{highlight, measure_images};
use implementations::block_rendering::{TEXT_LINE, TEXT_SIZE, element_id, render_item};
use implementations::document_parsing::{
    images_only, inline, parse_lines, setext_level, starts_block, strip_tags, task,
};
use implementations::pictures::render_images;
use implementations::preview_keys::CONTEXT;
use implementations::preview_rendering::{COLUMN_MAX_WIDTH, INSET_BOTTOM, INSET_TOP, INSET_X};
use implementations::preview_state::same_offset;
use implementations::scrolling::{
    SCROLL_STEP, advance_glide, arriving, glide, reveal_text, scroll,
};
use implementations::task_boxes::toggle_task;
use structs::list_glide::ListGlide;
use structs::parser::Parser;
use structs::render_context::Ctx;
