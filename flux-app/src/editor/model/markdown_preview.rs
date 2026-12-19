//! The Markdown preview's document as data: the blocks parsed from the text with their source
//! lines, the headings' anchors, links resolved against the document, a picture's box, the block
//! of an editor's line, a task box's edit, code highlighted by its fence's language.

/// The enums, one per file.
mod enums {
    pub(super) mod alert_kind;
    pub(super) mod destination;
    pub(super) mod dimension;
    pub(super) mod kind;
    pub(super) mod marker;
    pub(super) mod open;
}
/// The structs, one per file.
mod structs {
    pub(super) mod doc_block;
    pub(super) mod document;
    pub(super) mod image;
    pub(super) mod parser;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod alert_kind;
    pub(super) mod anchors;
    pub(super) mod background_work;
    pub(super) mod dimension;
    pub(super) mod document_parsing;
    pub(super) mod link_resolution;
    pub(super) mod parser;
    pub(super) mod pictures;
    pub(super) mod scroll_sync;
    pub(super) mod task_boxes;
}

pub use enums::alert_kind::AlertKind;
pub use enums::destination::Destination;
pub use enums::dimension::Dimension;
pub use enums::kind::Kind;
pub use enums::marker::Marker;
pub(in crate::editor) use implementations::anchors::anchors;
pub(in crate::editor) use implementations::background_work::highlight;
pub use implementations::document_parsing::parse_document;
pub use implementations::link_resolution::resolve;
pub(in crate::editor) use implementations::pictures::picture_box;
pub use implementations::scroll_sync::block_at_line;
pub(in crate::editor) use implementations::task_boxes::task_toggle;
pub use structs::doc_block::DocBlock;
pub use structs::document::Doc;
pub use structs::image::Image;

use enums::open::Open;
use implementations::anchors::assign_anchors;
use implementations::document_parsing::{
    images_only, inline, parse_lines, setext_level, starts_block, strip_tags, task,
};
use structs::parser::Parser;
