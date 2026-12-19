/// A frame to draw.
#[derive(Clone)]
pub enum Frame {
    /// macOS: the decoder's buffer, drawn by gpui's `surface` without a copy.
    #[cfg(target_os = "macos")]
    Surface(core_video::pixel_buffer::CVPixelBuffer),
    /// Elsewhere: the frame's pixels — BGRA, rows top to bottom, `width * 4` bytes a row; the
    /// app moves them into the image it draws.
    Pixels {
        width: u32,
        height: u32,
        bgra: Vec<u8>,
    },
}
