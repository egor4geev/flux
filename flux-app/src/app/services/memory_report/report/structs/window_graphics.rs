/// What the windows' renderers hold in all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowGraphics {
    /// The windows' own textures and buffers, together.
    pub windows: u64,
    /// What they share (macOS's instance buffers), once.
    pub shared: u64,
    /// What Metal has allocated for the whole process, when the platform says.
    pub device: Option<u64>,
}
