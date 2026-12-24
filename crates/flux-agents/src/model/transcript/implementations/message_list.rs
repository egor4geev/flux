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
pub(crate) fn is_hidden(kind: &EntryKind) -> bool {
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
        // The row above the message field shows it while it waits.
        EntryKind::User(user) => user.sender.is_none() && (user.queued || user.cancelled),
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

/// A message shows in one place: above the field while it waits, in the conversation once it is
/// taken. Another agent's message has no row above the field.
#[test]
fn a_waiting_message_is_not_in_the_conversation() {
    let message = |queued, cancelled, sender| {
        EntryKind::User(flux_agent::session::UserEntry {
            sender,
            uuid: None,
            text: "And the tests".into(),
            images: Vec::new(),
            queued,
            cancelled,
            at: None,
        })
    };
    let agent = Some(flux_agent::session::AgentSender::Parent("Claude".into()));
    assert!(is_hidden(&message(true, false, None)));
    assert!(is_hidden(&message(false, true, None)));
    assert!(!is_hidden(&message(false, false, None)));
    assert!(!is_hidden(&message(true, false, agent)));
}

#[test]
fn unknown_image_types_fall_back_to_png() {
    assert!(matches!(image_format("image/jpg"), ImageFormat::Jpeg));
    assert!(matches!(image_format("image/unknown"), ImageFormat::Png));
}
