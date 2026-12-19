use gpui::ImageFormat;
use std::path::Path;

/// The pictures the API takes.
pub(in crate::agents) fn image_format(path: &Path) -> Option<ImageFormat> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "gif" => ImageFormat::Gif,
        "webp" => ImageFormat::Webp,
        _ => return None,
    })
}

pub(in crate::agents) fn is_sendable(format: ImageFormat) -> bool {
    matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::Webp
    )
}

#[test]
fn image_extensions_ignore_case_and_reject_non_images() {
    assert!(image_format(Path::new("x.JpEg")).is_some_and(is_sendable));
    assert!(image_format(Path::new("x.txt")).is_none());
}
