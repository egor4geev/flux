/// A soft ellipse of the screen's own background over the mountains; all in shares of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Halo {
    pub center: (f32, f32),
    pub radius: (f32, f32),
    /// Where the background starts to clear (share of the radius), and where the mountains are
    /// fully seen.
    pub from: f32,
    pub to: f32,
}
