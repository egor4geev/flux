/// A strip as it is laid out: enough to tell where a dragged button would land.
#[derive(Clone, Copy, Debug)]
pub(in crate::frame::ui) struct StripShape {
    /// With what is scrolled out of sight.
    pub height: f32,
    /// The space before the first button and after the last one.
    pub inset: f32,
    /// From the top of a button to the top of the next one.
    pub pitch: f32,
    /// How many buttons stand at the top and at the bottom.
    pub top: usize,
    pub bottom: usize,
}
