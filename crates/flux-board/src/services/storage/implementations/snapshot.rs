use std::io::{self, Cursor};

use super::files::invalid;
use image::{ImageFormat, ImageReader, Limits};

pub(super) const MAX_PNG_BYTES: usize = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 16384;

pub(super) fn valid_size((width, height): (u32, u32)) -> bool {
    (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height)
}

/// Bound the decoded size before the gallery hands the PNG to its own decoder.
/// Decode once on save to catch broken captures. Lazy reads only need the header.
pub(super) fn dimensions(bytes: &[u8], verify_pixels: bool) -> io::Result<(u32, u32)> {
    if bytes.len() > MAX_PNG_BYTES || !bytes.ends_with(b"IEND\xaeB\x60\x82") {
        return Err(invalid("Invalid gallery PNG"));
    }
    let reader = || {
        let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        reader
    };
    let size = reader()
        .into_dimensions()
        .map_err(|_| invalid("Invalid PNG header"))?;
    if !valid_size(size) || u64::from(size.0) * u64::from(size.1) > 16 * 1024 * 1024 {
        return Err(invalid("Oversized gallery image"));
    }
    if verify_pixels {
        reader()
            .decode()
            .map_err(|_| invalid("Invalid PNG pixels"))?;
    }
    Ok(size)
}
