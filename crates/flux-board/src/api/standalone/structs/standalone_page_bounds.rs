/// Logical window coordinates of the standalone board stage, reported to the host so it can
/// position and hide/show the native web page cleanly under Flux overlays (ADR-048).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandalonePageBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// True when the board uses a narrow mobile phone frame centered inside the stage.
    pub phone_frame: bool,
    /// False while a dropdown menu or overlay covers the stage (host swaps to snapshot).
    pub visible: bool,
}
