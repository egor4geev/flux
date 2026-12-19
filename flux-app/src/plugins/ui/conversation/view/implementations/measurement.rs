use flux_plugin::api::ui::{Message, MessagePart, RichSpan, VideoKind};
use gpui::{FontWeight, TextRun, Window, font, px};

use crate::base::theme::{self, UiColors};
use crate::i18n::trf;
use crate::plugins::model::conversation::view::{fit, short_count};
use crate::plugins::ui::conversation::view::{
    BUBBLE_PADDING_X, FILE_ICON, PHOTO_HEIGHT, PHOTO_WIDTH, rich_runs,
};
use crate::plugins::ui::conversation::{keyboard, media, poll};

pub(in crate::plugins::ui::conversation) const TEXT_SIZE: f32 = 13.;

/// The width a bubble's content needs, up to `inner`: its widest text line as shaped, its
/// pictures, files and the like; code and link previews take the whole width.
pub(in crate::plugins::ui::conversation::view) fn natural_width(
    message: &Message,
    inner: f32,
    ui: UiColors,
    window: &mut Window,
) -> f32 {
    let mut width: f32 = 64.;
    if let Some(author) = message
        .author
        .as_ref()
        .filter(|author| author.avatar.is_some() || message.sponsored.is_some())
    {
        let mut name = font(theme::UI_FONT);
        name.weight = FontWeight::SEMIBOLD;
        width = width.max(shaped_width(&author.name, name, theme::TEXT_SM, window));
    }
    if let Some(forwarded) = &message.forwarded {
        width = width.max(lines_width(
            &trf("Forwarded from {0}", &[forwarded]),
            theme::TEXT_SM,
            window,
        ));
    }
    if message.reply.is_some() {
        width = width.max(180.);
    }
    // The time, "edited" and the mark; a post's views; an advertisement's label.
    let mut foot: f32 = if message.edited { 100. } else { 56. };
    if let Some(views) = message.views {
        foot += 18. + lines_width(&short_count(views), 10.5, window);
        if let Some(author) = message
            .author
            .as_ref()
            .filter(|author| author.avatar.is_none())
        {
            foot += 8. + lines_width(&author.name, 10.5, window).min(180.);
        }
    }
    if let Some(label) = &message.sponsored {
        foot = 8. + lines_width(label, 10.5, window);
    }
    width = width.max(foot);
    if let Some(topic) = &message.topic {
        let mut medium = font(theme::UI_FONT);
        medium.weight = FontWeight::MEDIUM;
        width = width.max(shaped_width(&topic.title, medium, theme::TEXT_SM, window) + 12.);
    }
    if !message.keyboard.is_empty() {
        let mut medium = font(theme::UI_FONT);
        medium.weight = FontWeight::MEDIUM;
        let texts: Vec<Vec<f32>> = message
            .keyboard
            .iter()
            .map(|row| {
                row.iter()
                    .map(|button| {
                        shaped_width(&button.text, medium.clone(), theme::TEXT_SM, window)
                    })
                    .collect()
            })
            .collect();
        // The keyboard is as wide as the bubble: its width less the bubble's padding.
        width = width.max(keyboard::needed_width(&texts) - 2. * BUBBLE_PADDING_X - 2.);
    }
    width = width.max(message.reactions.len() as f32 * 52.);
    let mut pictures = 0;
    for part in &message.parts {
        let part_width = part_width(part, &mut pictures, inner, ui, window);
        width = width.max(part_width);
    }
    width.ceil().min(inner)
}

/// The widest line of plain text in the UI font, as shaped.
fn lines_width(text: &str, size: f32, window: &mut Window) -> f32 {
    text.lines()
        .map(|line| shaped_width(line, font(theme::UI_FONT), size, window))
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
        MessagePart::Quote(spans) => rich_width(spans, ui, window) + 10.,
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
            let mut medium = font(theme::UI_FONT);
            medium.weight = FontWeight::MEDIUM;
            FILE_ICON + 11. + shaped_width(&file.name, medium, TEXT_SIZE, window).max(140.)
        }
        MessagePart::Placeholder(placeholder) => {
            22. + lines_width(&placeholder.text, TEXT_SIZE, window)
        }
        // ▶, a waveform worth looking at, the length.
        MessagePart::Voice(_) => inner.min(280.),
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
        .map(|line| shaped_width(line, font(theme::UI_FONT), TEXT_SIZE, window) * 1.06)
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
