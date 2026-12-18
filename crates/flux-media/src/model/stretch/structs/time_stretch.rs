pub(crate) struct Stretch {
    pub(in crate::model::stretch) speed: f64,
    /// A Hann window: two of them half a frame apart add up to one.
    pub(in crate::model::stretch) window: Vec<f32>,
    /// The input still needed; `input[0]` is the input's sample `base`.
    pub(in crate::model::stretch) input: Vec<f32>,
    pub(in crate::model::stretch) base: usize,
    /// No more input comes: past its end it is silence.
    pub(in crate::model::stretch) finished: bool,
    /// Where the speed puts the next frame, in the input's samples.
    pub(in crate::model::stretch) ideal: f64,
    /// Where the previous frame was taken (`None` before the first).
    pub(in crate::model::stretch) previous: Option<usize>,
    /// The previous frame's second half, windowed: the next frame's first half adds to it.
    pub(in crate::model::stretch) tail: Vec<f32>,
    /// The last tail went out: nothing more comes.
    pub(in crate::model::stretch) done: bool,
}
