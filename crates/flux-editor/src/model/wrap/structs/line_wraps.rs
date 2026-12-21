/// Where a line's rows start, and where the wrapped parts are placed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LineWraps {
    /// The columns (characters of the line) where the rows after the first start; empty — the line
    /// is one row.
    pub breaks: Vec<u32>,
    /// The display column (tab stops counted) at each break: a row's tabs expand from it.
    pub display_columns: Vec<u32>,
    /// Where the text of the wrapped parts starts, from the text's left edge: the indent.
    pub indent: f32,
}
