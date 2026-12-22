use gpui::GraphicsPurpose;

/// A window's textures of one purpose, as the report shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphicsLine {
    pub purpose: GraphicsPurpose,
    pub textures: usize,
    pub bytes: u64,
    /// The textures' size in device pixels, when they all have the same.
    pub size: Option<(u32, u32)>,
}
