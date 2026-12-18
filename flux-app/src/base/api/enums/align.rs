//! A Markdown table column's alignment (`base::markdown`).

/// A table column's alignment, from the colons of its separator (`:---`, `:---:`, `---:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}
