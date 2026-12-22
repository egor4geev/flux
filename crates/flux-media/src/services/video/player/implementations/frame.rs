use crate::services::video::player::Frame;

impl Frame {
    /// What its pixels take: the decoder's buffer, every plane of it (the app's memory report).
    pub fn bytes(&self) -> u64 {
        match self {
            #[cfg(target_os = "macos")]
            Frame::Surface(buffer) => {
                let size = match buffer.is_planar() {
                    true => (0..buffer.get_plane_count())
                        .map(|plane| {
                            buffer.get_bytes_per_row_of_plane(plane)
                                * buffer.get_height_of_plane(plane)
                        })
                        .sum(),
                    false => buffer.get_bytes_per_row() * buffer.get_height(),
                };
                size as u64
            }
            Frame::Pixels { bgra, .. } => bgra.len() as u64,
        }
    }
}
