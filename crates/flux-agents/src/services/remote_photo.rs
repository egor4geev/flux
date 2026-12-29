//! Prepare pixels for an explicit Flux Remote share on a background thread. Never upload
//! original file bytes, metadata, absolute paths or trailing data.

use std::fs::{File, Metadata};
use std::io::{Cursor, Read};
use std::path::{Component, Path};

use flux_plugin::claude_remote::RemoteImage;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits};

const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_UPLOAD: usize = 9 * 1024 * 1024;
const MAX_PIXELS: u64 = 32_000_000;
const MAX_EDGE: u32 = 4096;
const BAD_PATH: &str = "Use an existing project-relative image file without links.";
const INVALID: &str = "Use a valid PNG, JPEG or WebP image.";

/// Read a regular file below the chat's own project root. No symlinks, junctions, drives,
/// device streams, parent components, or network paths.
pub(crate) fn read_photo(root: &Path, path: &str) -> Result<Vec<u8>, &'static str> {
    let root = root.canonicalize().map_err(|_| BAD_PATH)?;
    let mut candidate = root.clone();
    for component in Path::new(path).components() {
        if component == Component::CurDir {
            continue;
        }
        let Component::Normal(name) = component else {
            return Err(BAD_PATH);
        };
        if name.to_string_lossy().contains(':') {
            return Err(BAD_PATH);
        }
        candidate.push(name);
        let metadata = candidate.symlink_metadata().map_err(|_| BAD_PATH)?;
        if !regular_component(&metadata) {
            return Err(BAD_PATH);
        }
    }
    let before = candidate.symlink_metadata().map_err(|_| BAD_PATH)?;
    if !before.is_file() || !candidate.canonicalize().is_ok_and(|p| p.starts_with(&root)) {
        return Err(BAD_PATH);
    }
    let file = File::open(&candidate).map_err(|_| BAD_PATH)?;
    let opened = file.metadata().map_err(|_| BAD_PATH)?;
    if !opened.is_file() || !candidate.canonicalize().is_ok_and(|p| p.starts_with(&root)) {
        return Err(BAD_PATH);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if before.dev() != opened.dev() || before.ino() != opened.ino() || opened.nlink() != 1 {
            return Err(BAD_PATH);
        }
    }
    let mut data = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut data)
        .map_err(|_| BAD_PATH)?;
    if data.len() as u64 > MAX_FILE {
        return Err("The image must be at most 16 MiB.");
    }
    Ok(data)
}

fn regular_component(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return false;
        }
    }
    metadata.is_dir() || metadata.is_file()
}

/// Keep text screenshots lossless where possible and orient camera photos before dropping EXIF.
pub(crate) fn prepare(bytes: &[u8], caption: Option<String>) -> Result<RemoteImage, &'static str> {
    if bytes.len() as u64 > MAX_FILE {
        return Err("The image must be at most 16 MiB.");
    }
    let format = image::guess_format(bytes).map_err(|_| INVALID)?;
    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP
    ) {
        return Err(INVALID);
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(160 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| INVALID)?;
    let (width, height) = decoder.dimensions();
    if width == 0
        || height == 0
        || u64::from(width) * u64::from(height) > MAX_PIXELS
        || decoder.total_bytes() > 128 * 1024 * 1024
    {
        return Err("Invalid image dimensions or image larger than 32 megapixels.");
    }
    let orientation = decoder.orientation().map_err(|_| INVALID)?;
    let mut pixels = DynamicImage::from_decoder(decoder).map_err(|_| INVALID)?;
    pixels.apply_orientation(orientation);
    if width.max(height) > MAX_EDGE {
        pixels = pixels.resize(MAX_EDGE, MAX_EDGE, image::imageops::FilterType::Triangle);
    }
    let mut data = Vec::new();
    if format != ImageFormat::Jpeg {
        let rgba = pixels.to_rgba8();
        image::codecs::png::PngEncoder::new(&mut data)
            .write_image(
                &rgba,
                rgba.width(),
                rgba.height(),
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|_| INVALID)?;
    }
    let (media_type, name) = if data.is_empty() || data.len() > MAX_UPLOAD {
        data.clear();
        let rgb = pixels.into_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 90)
            .encode(
                &rgb,
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|_| INVALID)?;
        if data.len() > MAX_UPLOAD {
            return Err("Image too large after compression. Resize it and try again.");
        }
        ("image/jpeg", "photo.jpg")
    } else {
        ("image/png", "photo.png")
    };
    Ok(RemoteImage {
        media_type: media_type.into(),
        filename: Some(name.into()),
        caption,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sample(format: ImageFormat) -> Vec<u8> {
        let mut file = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(48, 36)
            .write_to(&mut file, format)
            .unwrap();
        file.into_inner()
    }

    #[test]
    fn transcodes_pixels_without_passing_through_original_file_data() {
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let mut input = sample(format);
            input.extend_from_slice(b"private-suffix");
            let caption = Some("Проверка 1 < 2 🧭".to_owned());
            let photo = prepare(&input, caption.clone()).unwrap();
            assert_eq!(photo.caption, caption);
            assert_eq!(
                photo.media_type,
                if format == ImageFormat::Jpeg {
                    "image/jpeg"
                } else {
                    "image/png"
                }
            );
            let decoded = image::load_from_memory(&photo.data).unwrap();
            assert_eq!((decoded.width(), decoded.height()), (48, 36));
            assert!(!photo.data.windows(14).any(|s| s == b"private-suffix"));
            assert!(!photo.filename.unwrap().contains('/'));
        }
    }

    #[test]
    fn rejects_corrupt_disguised_and_oversize_uploads() {
        for bytes in [
            &b"not an image"[..],
            b"<svg></svg>",
            &sample(ImageFormat::Png)[..20],
            &sample(ImageFormat::Gif),
        ] {
            assert!(prepare(bytes, None).is_err());
        }
        assert!(prepare(&vec![0; MAX_FILE as usize + 1], None).is_err());
    }

    #[test]
    fn file_source_is_local_relative_regular_and_bounded() {
        let dir = std::env::temp_dir().join(format!("flux-remote-photo-{}", std::process::id()));
        let project = dir.join("demo");
        fs::create_dir_all(project.join("shots")).unwrap();
        let path = "shots/фото 1.png";
        let png = sample(ImageFormat::Png);
        fs::write(project.join(path), &png).unwrap();
        fs::write(dir.join("external.png"), &png).unwrap();
        assert_eq!(read_photo(&project, path).unwrap(), png);
        for path in [
            "../external.png",
            "shots/../../external.png",
            "shots",
            "x:alt",
            "https://example.test/a.jpg",
            "absent",
            project.join(path).to_str().unwrap(),
        ] {
            assert!(read_photo(&project, path).is_err(), "{path}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.join("external.png"), project.join("link.png")).unwrap();
            std::os::unix::fs::symlink(&dir, project.join("escaped")).unwrap();
            fs::hard_link(dir.join("external.png"), project.join("hard.png")).unwrap();
            for path in ["link.png", "escaped/external.png", "hard.png"] {
                assert!(read_photo(&project, path).is_err());
            }
        }
        File::create(project.join("big"))
            .unwrap()
            .set_len(MAX_FILE + 1)
            .unwrap();
        assert!(read_photo(&project, "big").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
