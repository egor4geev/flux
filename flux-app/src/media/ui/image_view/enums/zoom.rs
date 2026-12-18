/// How large the picture is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::media::ui::image_view) enum Zoom {
    /// The whole picture in the tab, never larger than 100 %.
    Fit,
    Scale(f32),
}
