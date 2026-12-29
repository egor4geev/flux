//! Selection endpoints, word ranges, stored text and the text to copy.

mod structs {
    pub(super) mod part;
    pub(super) mod point;
    pub(super) mod selection;
    pub(super) mod text;
    pub(super) mod texts;
}
mod implementations {
    pub(super) mod copying;
    pub(super) mod drawn_texts;
    pub(super) mod selection;
    pub(super) mod words;
}

pub use implementations::copying::selected_text;
pub use implementations::drawn_texts::range_in;
pub use implementations::drawn_texts::{Drawn, match_line, prune, set_clip_bottom, text_boxes};
pub use implementations::words::{text_at, word_at};
use structs::part::Part;
pub use structs::point::Point;
pub use structs::selection::Selection;
pub use structs::text::Text;
pub use structs::texts::Texts;
