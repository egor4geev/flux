/// A step of the output: `HOP` samples (fewer at the very end) and the stretch of the input they
/// stand for, in the input's samples.
pub(crate) struct Piece {
    pub samples: Vec<f32>,
    pub from: f64,
    pub to: f64,
}
