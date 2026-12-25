use flux_plugin::api::ui::{Delivery, Message, MessagePart, RichSpan, VideoKind};
use gpui::{FontWeight, TextRun, Window, font, px};

use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};
use crate::model::conversation::view::{fit, message_clock, short_count};
use crate::ui::conversation::view::{
    FILE_ICON, META_SIZE, PHOTO_HEIGHT, PHOTO_WIDTH, TEXT_SIZE, rich_runs,
};
use crate::ui::conversation::{media, poll};

/// The room of a reaction's chip but its text: the padding, the gaps, its emoji.
const CHIP_ROOM: f32 = 42.;

/// The width a bubble's content needs, up to `inner`: its widest text line as shaped, its
/// pictures, files and the like; code and link previews take the whole width.
pub(in crate::ui::conversation::view) fn natural_width(
    message: &Message,
    inner: f32,
    ui: UiColors,
    window: &mut Window,
) -> f32 {
    let mut width = heading_width(message, window).max(foot_width(message, window));
    let mut pictures = 0;
    for part in &message.parts {
        width = width.max(part_width(part, &mut pictures, inner, ui, window));
    }
    width.ceil().min(inner)
}

/// What is over the text: the author, the topic, whom it is forwarded from, a quote.
fn heading_width(message: &Message, window: &mut Window) -> f32 {
    let weight = |weight: FontWeight| {
        let mut font = font(theme::ui_font());
        font.weight = weight;
        font
    };
    let mut width: f32 = 0.;
    let named = |avatar: bool| avatar || message.sponsored.is_some();
    if let Some(author) = (message.author.as_ref()).filter(|author| named(author.avatar.is_some()))
    {
        let name = weight(FontWeight::SEMIBOLD);
        width = width.max(shaped_width(&author.name, name, theme::TEXT_MD, window));
    }
    if let Some(topic) = &message.topic {
        let medium = weight(FontWeight::MEDIUM);
        width = width.max(shaped_width(&topic.title, medium, theme::TEXT_SM, window) + 12.);
    }
    if let Some(forwarded) = &message.forwarded {
        let line = trf("Forwarded from {0}", &[forwarded]);
        width = width.max(lines_width(&line, theme::TEXT_SM, window));
    }
    if let Some(quote) = &message.reply {
        let line = quote.text.lines().next().unwrap_or_default();
        let name = weight(FontWeight::SEMIBOLD);
        let quoted = lines_width(line, theme::TEXT_SM, window).max(shaped_width(
            &quote.author,
            name,
            theme::TEXT_SM,
            window,
        ));
        // A long one is cut: it doesn't widen a short answer much.
        width = width.max((quoted + 22.).clamp(120., 260.));
    }
    if let Some(label) = &message.sponsored {
        width = width.max(lines_width(label, theme::TEXT_SM, window) + 60.);
        for button in message.keyboard.iter().flatten() {
            width = width.max(lines_width(&button.text, theme::TEXT_MD, window) + 26.);
        }
    }
    width
}

/// The bubble's foot: the reactions, a post's author and views, "edited", the time, the mark.
pub(in crate::ui::conversation::view) fn foot_width(message: &Message, window: &mut Window) -> f32 {
    if message.sponsored.is_some() {
        return 0.;
    }
    let mut width = lines_width(&message_clock(message), META_SIZE, window);
    if message.delivery.is_some() {
        width += 18.;
    }
    if message.edited {
        width += 4. + lines_width(tr("edited"), META_SIZE, window);
    }
    if let Some(views) = message.views {
        width += 30. + lines_width(&short_count(views), META_SIZE, window);
        if let Some(author) = (message.author.as_ref()).filter(|author| author.avatar.is_none()) {
            width += 8. + lines_width(&author.name, META_SIZE, window).min(180.);
        }
    }
    for reaction in &message.reactions {
        width += CHIP_ROOM + 5. + lines_width(&reaction.count.to_string(), 11.5, window);
    }
    if message.delivery == Some(Delivery::Failed) {
        // The words, their icon and the way to send it again.
        width = width.max(lines_width(tr("Couldn’t send"), theme::TEXT_SM, window) + 140.);
    }
    width + 1.
}

/// The widest line of plain text in the UI font, as shaped.
fn lines_width(text: &str, size: f32, window: &mut Window) -> f32 {
    text.lines()
        .map(|line| shaped_width(line, font(theme::ui_font()), size, window))
        .fold(0., f32::max)
}

/// The width one part of a message needs, up to `inner`; counts the pictures seen so far.
fn part_width(
    part: &MessagePart,
    pictures: &mut usize,
    inner: f32,
    ui: UiColors,
    window: &mut Window,
) -> f32 {
    match part {
        MessagePart::Text(spans) | MessagePart::Notice(spans) => rich_width(spans, ui, window),
        MessagePart::Quote(spans) => rich_width(spans, ui, window) + 11.,
        MessagePart::Code(_) | MessagePart::Link(_) => inner,
        MessagePart::Image(spec) | MessagePart::Sticker(spec) => {
            *pictures += 1;
            if *pictures > 1 {
                inner.min(PHOTO_WIDTH)
            } else {
                fit(
                    spec.width,
                    spec.height,
                    inner.min(PHOTO_WIDTH),
                    PHOTO_HEIGHT,
                )
                .0
            }
        }
        // The name is drawn in the medium weight.
        MessagePart::File(file) => {
            let mut medium = font(theme::ui_font());
            medium.weight = FontWeight::MEDIUM;
            FILE_ICON + 10. + shaped_width(&file.name, medium, TEXT_SIZE, window).max(140.)
        }
        MessagePart::Placeholder(placeholder) => {
            22. + lines_width(&placeholder.text, TEXT_SIZE, window)
        }
        // ▶, a waveform worth looking at, the length.
        MessagePart::Voice(_) => inner.min(media::VOICE_WIDTH),
        MessagePart::Poll(_) => inner.min(poll::WIDTH),
        MessagePart::Video(spec) => match spec.kind {
            VideoKind::Round => media::ROUND_SIDE,
            VideoKind::Video | VideoKind::Gif => {
                fit(
                    spec.poster.width,
                    spec.poster.height,
                    inner.min(PHOTO_WIDTH),
                    PHOTO_HEIGHT,
                )
                .0
            }
        },
    }
}

/// The width of rich spans as one line each (a line break starts another).
fn rich_width(spans: &[RichSpan], ui: UiColors, window: &mut Window) -> f32 {
    let (text, runs, ..) = rich_runs(spans, true, ui);
    if text.is_empty() {
        return 0.;
    }
    if !text.contains('\n') {
        return f32::from(
            window
                .text_system()
                .shape_line(text.into(), px(TEXT_SIZE), &runs, None)
                .width,
        ) + 1.;
    }
    // Lines in the regular font, with a little room for bold and code.
    text.lines()
        .map(|line| shaped_width(line, font(theme::ui_font()), TEXT_SIZE, window) * 1.06)
        .fold(0., f32::max)
}

fn shaped_width(text: &str, run_font: gpui::Font, size: f32, window: &mut Window) -> f32 {
    if text.is_empty() {
        return 0.;
    }
    let run = TextRun {
        len: text.len(),
        font: run_font,
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .shape_line(text.to_string().into(), px(size), &[run], None)
            .width,
    ) + 1.
}
