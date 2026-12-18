use crate::plugins::ui::gallery::Row;

/// The grid at a width: its rows, where each starts, the square's side.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::plugins::ui::gallery) struct Grid {
    pub(in crate::plugins::ui::gallery) rows: Vec<(Row, f32)>,
    pub(in crate::plugins::ui::gallery) side: f32,
    pub(in crate::plugins::ui::gallery) height: f32,
}
