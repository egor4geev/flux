//! A photo for a vision agent: decoded within limits, scaled down, one compact JPEG.

use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ImageReader, Limits, RgbImage};

use crate::MediaError;
use crate::api::PreparedImage;

/// Maximum image dimension accepted before rejecting decompression bombs.
const MAX_DECODE_DIMENSION: u32 = 16_384;

/// Maximum decoded memory allowed per image (128 MB).
const MAX_DECODE_BYTES: u64 = 128 << 20;

/// Decodes an image file, downscales it if either side exceeds `max_dim`, and encodes a compact
/// JPEG in memory for vision agents.
pub fn prepare_image(
    path: &Path,
    max_dim: u32,
    jpeg_quality: u8,
) -> Result<PreparedImage, MediaError> {
    if !path.is_file() {
        return Err(MediaError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} not found", path.display()),
        )));
    }
    let max_dim = max_dim.clamp(64, 4096);
    let quality = jpeg_quality.clamp(40, 95);

    let file = File::open(path)?;
    let mut reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(|err| MediaError::Format(format!("image format: {err}")))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODE_DIMENSION);
    limits.max_image_height = Some(MAX_DECODE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);

    let decoded = reader
        .decode()
        .map_err(|err| MediaError::Format(format!("image decode: {err}")))?;
    let resized = if decoded.width() > max_dim || decoded.height() > max_dim {
        decoded.resize(max_dim, max_dim, FilterType::Triangle)
    } else {
        decoded
    };
    let rgb = resized.to_rgb8();
    let (width, height) = (rgb.width(), rgb.height());
    let data = encode_jpeg(&rgb, quality)?;
    Ok(PreparedImage {
        data,
        media_type: "image/jpeg".to_string(),
        width,
        height,
    })
}

pub(in crate::services::extract) fn encode_jpeg(
    img: &RgbImage,
    quality: u8,
) -> Result<Vec<u8>, MediaError> {
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(Cursor::new(&mut out), quality);
    encoder
        .encode(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|err| MediaError::Format(format!("JPEG encode: {err}")))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn prepare_image_downscales_and_encodes_jpeg() {
        let dir = std::env::temp_dir().join(format!("flux-media-img-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let src = dir.join("big.png");
        let img = RgbImage::from_pixel(2000, 1000, Rgb([40, 120, 200]));
        img.save(&src).expect("save png");

        let prepared = prepare_image(&src, 640, 80).expect("prepare_image");
        assert_eq!(prepared.media_type, "image/jpeg");
        assert_eq!(prepared.width, 640);
        assert_eq!(prepared.height, 320);
        let roundtrip = image::load_from_memory(&prepared.data).expect("valid jpeg");
        assert_eq!((roundtrip.width(), roundtrip.height()), (640, 320));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
