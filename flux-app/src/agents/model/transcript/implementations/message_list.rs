use flux_agent::EntryKind;
use gpui::ImageFormat;

pub(crate) fn image_format(media_type: &str) -> ImageFormat {
    match media_type {
        "image/jpeg" | "image/jpg" => ImageFormat::Jpeg,
        "image/gif" => ImageFormat::Gif,
        "image/webp" => ImageFormat::Webp,
        _ => ImageFormat::Png,
    }
}

/// Thinking that is over with nothing to show — no text (the CLI didn't summarize it) and no
/// known time — and an empty text: no row, the activity line said it while it lasted.
pub(in crate::agents) fn is_hidden(kind: &EntryKind) -> bool {
    match kind {
        EntryKind::Thinking {
            text,
            streaming: false,
            duration,
            ..
        } => text.trim().is_empty() && duration.is_none_or(|duration| duration.as_secs() == 0),
        EntryKind::Text {
            text,
            streaming: false,
        } => text.trim().is_empty(),
        _ => false,
    }
}

#[test]
fn blank_text_disappears_only_after_streaming() {
    let blank = |streaming| EntryKind::Text {
        text: " \n".into(),
        streaming,
    };
    assert!(!is_hidden(&blank(true)));
    assert!(is_hidden(&blank(false)));
}

#[test]
fn unknown_image_types_fall_back_to_png() {
    assert!(matches!(image_format("image/jpg"), ImageFormat::Jpeg));
    assert!(matches!(image_format("image/unknown"), ImageFormat::Png));
}
