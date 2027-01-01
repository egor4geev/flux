//! What the variables of a frame hold, at the lines of its function that name them.

/// The types, one per file.
mod structs {
    pub(super) mod held;
    pub(super) mod line_values;
}
/// The code.
mod implementations {
    pub(super) mod placing;
}

pub(crate) use implementations::placing::inline_values;
pub(crate) use structs::held::Held;
pub(crate) use structs::line_values::LineValues;
