/// The geometry of a window: what the density of rows, the size of icons and the style of panels
/// (Settings → Appearance → Interface) change. The rest of the sizes are constants. Read once per
/// frame, as the colors are: [`metrics`](crate::ui::components::metrics).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    /// A row of a list or a tree.
    pub row: f32,
    /// The strip of tabs, and a tab in it.
    pub tab_strip: f32,
    pub tab: f32,
    pub status_bar: f32,
    /// The gap between islands and from the islands to the window's edges; none in Flat.
    pub gap: f32,
    /// The corners of an island; none in Flat.
    pub island_radius: f32,
    /// A strip of tools: its icons, the buttons around them, its width.
    pub strip_icon: f32,
    pub strip_button: f32,
    pub strip: f32,
}
