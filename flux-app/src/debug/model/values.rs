//! Values as a list shows them: in one line, in a color by what they are.

mod enums {
    pub(super) mod value_tone;
}

mod implementations {
    pub(super) mod reading;
}

pub(crate) use enums::value_tone::ValueTone;
pub(crate) use implementations::reading::{in_line, tone};
