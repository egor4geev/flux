/// The paint of a place at a time of day (`0xRRGGBB`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneColors {
    pub sky: u32,
    /// The air between the ridges, and the sky at the horizon.
    pub haze: u32,
    /// The ridges, the far one first.
    pub ridges: [u32; 5],
    pub snow: u32,
}
