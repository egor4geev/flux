use flux_plugin::api::ui::{ImageSpec, Message, MessagePart};

/// Messages of one run: the same side and author, no notice between.
pub(in crate::plugins::ui::conversation::view) fn same_run(a: &Message, b: &Message) -> bool {
    let notice = |message: &Message| matches!(message.parts.first(), Some(MessagePart::Notice(_)));
    a.outgoing == b.outgoing
        && !notice(a)
        && !notice(b)
        && a.author.as_ref().map(|author| &author.name)
            == b.author.as_ref().map(|author| &author.name)
}

/// True when `old` and `new` produce the exact same laid-out box dimensions (so updating the
/// message in place — e.g. as photos, thumbnails, full sizes, videos, avatars, progress or
/// delivery marks arrive — does not need to re-measure the list item).
pub(in crate::plugins::ui::conversation::view) fn layout_same(
    old: &Message,
    new: &Message,
) -> bool {
    old.outgoing == new.outgoing
        && old.date == new.date
        && old.edited == new.edited
        && old.delivery.is_some() == new.delivery.is_some()
        && author_layout_same(old.author.as_ref(), new.author.as_ref())
        && old.forwarded == new.forwarded
        && old.reply == new.reply
        && old.reactions == new.reactions
        && old.views == new.views
        && old.topic == new.topic
        && old.sponsored == new.sponsored
        && old.keyboard == new.keyboard
        && old.parts.len() == new.parts.len()
        && old
            .parts
            .iter()
            .zip(&new.parts)
            .all(|(a, b)| part_layout_same(a, b))
}

fn author_layout_same(
    a: Option<&flux_plugin::api::ui::MessageAuthor>,
    b: Option<&flux_plugin::api::ui::MessageAuthor>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.name == b.name && a.avatar.is_some() == b.avatar.is_some(),
        _ => false,
    }
}

fn image_layout_same(a: &ImageSpec, b: &ImageSpec) -> bool {
    a.width == b.width && a.height == b.height && a.shape == b.shape
}

fn part_layout_same(a: &MessagePart, b: &MessagePart) -> bool {
    match (a, b) {
        (MessagePart::Image(a), MessagePart::Image(b))
        | (MessagePart::Sticker(a), MessagePart::Sticker(b)) => image_layout_same(a, b),
        (MessagePart::Video(a), MessagePart::Video(b)) => {
            a.kind == b.kind
                && a.poster.width == b.poster.width
                && a.poster.height == b.poster.height
        }
        (MessagePart::Voice(_), MessagePart::Voice(_)) => true,
        (MessagePart::File(a), MessagePart::File(b)) => {
            a.name == b.name && a.size == b.size && a.progress.is_some() == b.progress.is_some()
        }
        (MessagePart::Link(a), MessagePart::Link(b)) => {
            a.url == b.url
                && a.site == b.site
                && a.title == b.title
                && a.description == b.description
                && match (&a.image, &b.image) {
                    (None, None) => true,
                    (Some(a), Some(b)) => image_layout_same(a, b),
                    _ => false,
                }
        }
        _ => a == b,
    }
}

pub(in crate::plugins::ui::conversation::view) fn code_parts_changed(
    old: &Message,
    new: &Message,
) -> bool {
    fn codes(message: &Message) -> impl Iterator<Item = (usize, &flux_plugin::api::ui::CodeBlock)> {
        message
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, part)| match part {
                MessagePart::Code(code) => Some((i, code)),
                _ => None,
            })
    }
    codes(old).ne(codes(new))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_plugin::api::ui::{AvatarSpec, Delivery, ImageShape, VideoKind};

    #[test]
    fn media_downloads_and_avatars_preserve_message_layout() {
        use flux_plugin::api::ui::{MessageAuthor, VideoSpec, VoiceSpec};

        let base_photo = ImageSpec {
            path: None,
            full: None,
            preview: Some(vec![1, 2, 3]),
            width: 1280,
            height: 960,
            shape: ImageShape::Rounded,
            play: false,
            label: None,
            progress: Some(0.4),
            animation: None,
        };
        let mut a = Message {
            id: "1".into(),
            order: 1,
            outgoing: false,
            author: Some(MessageAuthor {
                name: "Anna".into(),
                color: 1,
                avatar: Some(AvatarSpec {
                    image: None,
                    initials: "A".into(),
                    color: 1,
                }),
            }),
            date: 1_700_000_000,
            edited: false,
            delivery: Some(Delivery::Sent),
            forwarded: None,
            reply: None,
            parts: vec![
                MessagePart::Image(base_photo.clone()),
                MessagePart::Video(VideoSpec {
                    kind: VideoKind::Video,
                    poster: base_photo.clone(),
                    path: None,
                    duration: 15,
                    autoplay: false,
                    unheard: true,
                }),
                MessagePart::Voice(VoiceSpec {
                    path: None,
                    duration: 9,
                    waveform: vec![5, 10],
                    progress: Some(0.5),
                    unheard: true,
                }),
            ],
            reactions: Vec::new(),
            actions: None,
            views: None,
            topic: None,
            sponsored: None,
            keyboard: Vec::new(),
        };

        // Downloading photo, full-size photo, video poster, video file, voice file, avatar,
        // delivery receipt, and unheard flags must keep `layout_same` true.
        let mut b = a.clone();
        b.delivery = Some(Delivery::Read);
        b.author.as_mut().unwrap().avatar.as_mut().unwrap().image = Some("/tmp/av.jpg".into());
        if let MessagePart::Image(spec) = &mut b.parts[0] {
            spec.path = Some("/tmp/photo.jpg".into());
            spec.full = Some("/tmp/photo_full.jpg".into());
            spec.preview = None;
            spec.progress = None;
        }
        if let MessagePart::Video(spec) = &mut b.parts[1] {
            spec.poster.path = Some("/tmp/thumb.jpg".into());
            spec.poster.progress = None;
            spec.path = Some("/tmp/vid.mp4".into());
            spec.unheard = false;
        }
        if let MessagePart::Voice(spec) = &mut b.parts[2] {
            spec.path = Some("/tmp/voice.ogg".into());
            spec.progress = None;
            spec.unheard = false;
        }
        assert!(layout_same(&a, &b));

        // Changing photo dimensions, adding caption text, or editing changes layout.
        let mut c = b.clone();
        if let MessagePart::Image(spec) = &mut c.parts[0] {
            spec.height = 720;
        }
        assert!(!layout_same(&b, &c));

        a.edited = true;
        assert!(!layout_same(&a, &b));
    }
}
