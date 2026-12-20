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

pub(in crate::base) use implementations::copying::selected_text;
pub(in crate::base) use implementations::drawn_texts::range_in;
pub use implementations::drawn_texts::{Drawn, prune};
pub use implementations::words::{text_at, word_at};
use structs::part::Part;
pub use structs::point::Point;
pub use structs::selection::Selection;
pub use structs::text::Text;
pub use structs::texts::Texts;
