use crate::plugins::model::conversation::view::local_seconds;
use flux_plugin::api::ui::{ImageShape, ImageSpec, Message, MessagePart, VideoKind};
use std::collections::HashMap;

/// Finds a loaded message in feed order during conversation updates.
pub(in crate::plugins) fn position(
    messages: &HashMap<String, Message>,
    order: &[String],
    id: &str,
) -> Option<usize> {
    let message = messages.get(id)?;
    let key = (message.order, id);
    let ix = order.partition_point(|other| (messages[other].order, other.as_str()) < key);
    (order.get(ix).map(String::as_str) == Some(id)).then_some(ix)
}

/// Finds the insertion point during a put, breaking ties by message id.
pub(in crate::plugins) fn insertion_index(
    messages: &HashMap<String, Message>,
    order: &[String],
    message: &Message,
    id: &str,
) -> usize {
    let key = (message.order, id.to_owned());
    order.partition_point(|other| (messages[other].order, other.clone()) < key)
}

/// Day separator, unread separator, start of run and end of run, in that order.
pub(in crate::plugins) type RowFlags = (bool, bool, bool, bool);

/// Computes separators and grouping while preparing a feed row.
pub(in crate::plugins) fn row_flags(
    message: &Message,
    previous: Option<&Message>,
    next: Option<&Message>,
    local: i64,
    unread_from: Option<&str>,
    id: &str,
) -> RowFlags {
    // An advertisement (part 5) follows the last post without a day's line of its own.
    let new_day = message.sponsored.is_none()
        && previous.is_none_or(|previous| {
            local_seconds(previous.date).div_euclid(86_400) != local.div_euclid(86_400)
        });
    let unread_line = unread_from == Some(id);
    let first_of_run = new_day || unread_line || previous.is_none_or(|p| !same_run(p, message));
    let last_of_run = next.is_none_or(|next| {
        !same_run(message, next)
            || local_seconds(next.date).div_euclid(86_400) != local.div_euclid(86_400)
            || unread_from == Some(next.id.as_str())
    });

    (new_day, unread_line, first_of_run, last_of_run)
}

/// Collects code blocks with their part indices before the view highlights a row.
pub(in crate::plugins) fn code_parts(
    message: &Message,
) -> Vec<(usize, flux_plugin::api::ui::CodeBlock)> {
    message
        .parts
        .iter()
        .enumerate()
        .filter_map(|(part, kind)| match kind {
            MessagePart::Code(code) => Some((part, code.clone())),
            _ => None,
        })
        .collect()
}

/// Decides whether a message stands alone without a bubble during row layout.
pub(in crate::plugins) fn sticker_only(message: &Message) -> bool {
    // A sticker, or a round video message, alone goes without a bubble.
    message.parts.len() == 1
        && match &message.parts[0] {
            MessagePart::Sticker(_) => true,
            MessagePart::Image(spec) => spec.shape == ImageShape::Circle,
            MessagePart::Video(spec) => spec.kind == VideoKind::Round,
            _ => false,
        }
        && message.reply.is_none()
}

/// Messages of one run: the same side and author, no notice between.
fn same_run(a: &Message, b: &Message) -> bool {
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
pub(in crate::plugins) fn layout_same(old: &Message, new: &Message) -> bool {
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

pub(in crate::plugins) fn code_parts_changed(old: &Message, new: &Message) -> bool {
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
    use super::super::fixtures;
    use super::*;
    use flux_plugin::api::ui::{AvatarSpec, Delivery};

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

    #[test]
    fn order_breaks_ties_by_id_and_finds_only_loaded_messages() {
        let a = fixtures::message("a", 7, 0);
        let b = fixtures::message("b", 7, 0);
        let c = fixtures::message("c", 7, 0);
        let messages = HashMap::from([(a.id.clone(), a), (c.id.clone(), c)]);
        let order = ["a".to_owned(), "c".to_owned()];
        assert_eq!(insertion_index(&messages, &order, &b, &b.id), 1);
        assert_eq!(position(&messages, &order, "b"), None);
        assert_eq!(position(&messages, &order, "c"), Some(1));
    }

    #[test]
    fn unread_and_day_boundaries_split_runs() {
        let a = fixtures::message("a", 1, 0);
        let b = fixtures::message("b", 2, 0);
        let c = fixtures::message("c", 3, 0);
        let local = local_seconds(0);
        let flags = |unread| row_flags(&b, Some(&a), Some(&c), local, unread, &b.id);
        assert_eq!(flags(None), (false, false, false, false));
        assert_eq!(flags(Some("b")), (false, true, true, false));
        assert_eq!(flags(Some("c")), (false, false, false, true));
        let later = fixtures::message("d", 4, 172_800);
        assert_eq!(
            row_flags(
                &later,
                Some(&b),
                None,
                local_seconds(later.date),
                None,
                &later.id
            ),
            (true, false, true, true)
        );
    }

    #[test]
    fn round_media_stands_alone_and_code_keeps_its_part_index() {
        use flux_plugin::api::ui::CodeBlock;
        let mut message = fixtures::message("a", 1, 0);
        message.parts = vec![MessagePart::Image(ImageSpec {
            path: None,
            full: None,
            preview: None,
            width: 10,
            height: 10,
            shape: ImageShape::Circle,
            play: false,
            label: None,
            progress: None,
            animation: None,
        })];
        assert!(sticker_only(&message));
        let code = CodeBlock {
            text: "42".into(),
            language: None,
        };
        message.parts.push(MessagePart::Code(code.clone()));
        assert!(!sticker_only(&message));
        assert_eq!(code_parts(&message), vec![(1, code)]);
    }
}
