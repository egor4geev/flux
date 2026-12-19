/// Responsive panel geometry shared by canvas fitting and all overlays.
#[derive(Debug, Clone, Copy)]
pub(in crate::flows::ui) struct OverlayMetrics {
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub margin: f32,
    pub left_w: f32,
    pub inspector_w: f32,
    pub pulse_h: f32,
    pub left_open: bool,
    pub pulse_open: bool,
    pub inspector_open: bool,
    pub left_t: f32,
    pub pulse_t: f32,
    pub inspector_t: f32,
}
