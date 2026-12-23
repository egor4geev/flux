use crate::model::landscape::Halo;

/// How a screen shows the mountains: where they melt into its background, and how strong they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Composition {
    /// The strength of the picture from its top (0) to its bottom (1): `(place, strength)`.
    pub fade: &'static [(f32, f32)],
    /// The clear place behind the logo or the text.
    pub halo: Option<Halo>,
    /// The strength of the whole picture.
    pub opacity: f32,
    /// Pines on every ridge and water below them, whatever the place (private notes).
    pub wooded: bool,
}
