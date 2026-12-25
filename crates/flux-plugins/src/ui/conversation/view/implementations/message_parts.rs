use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{
    FileSpec, ImageSpec, LinkPreview, Message, MessagePart, MessageQuote, PlaceholderSpec,
    RichSpan, VideoKind,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, InteractiveText, MouseButton, MouseDownEvent,
    SharedString, StyledText, Window, div, px, relative,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon, plugin_icon};
use crate::base::markdown::{self};
use crate::base::selection::{Collect, Joint};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::file_size;
use crate::model::conversation::view::{fit, shown_addresses};
use crate::ui::conversation::view::{
    ALBUM_GAP, Conversation, FILE_ICON, LINE_HEIGHT, Look, PHOTO_HEIGHT, PHOTO_WIDTH, STICKER_SIZE,
    TEXT_SIZE, quote_block, render_notice, render_picture, rich_runs,
};

impl Conversation {
    /// The message's parts, and whether one of them took the transcript's `→A`.
    pub(in crate::ui::conversation::view) fn render_parts(
        &self,
        message: &Message,
        look: &Look,
        inner: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, bool) {
        let mut content = Vec::new();
        let mut transcript = false;
        let mut parts = message.parts.iter().enumerate().peekable();
        while let Some((index, part)) = parts.next() {
            if let MessagePart::Image(spec) = part {
                // Pictures in a row make an album.
                let mut album = vec![(index, spec.clone())];
                while let Some((next, MessagePart::Image(spec))) = parts.peek() {
                    album.push((*next, spec.clone()));
                    parts.next();
                }
                content.push(self.render_album(&message.id, &album, inner, window, cx));
                continue;
            }
            // `→A` of a voice message or a round video stands by the first of them.
            let speaks = match part {
                MessagePart::Voice(_) => true,
                MessagePart::Video(spec) => spec.kind == VideoKind::Round,
                _ => false,
            };
            let button = (speaks && !transcript)
                .then(|| self.render_transcript_button(&message.id, look.ui, cx))
                .flatten();
            transcript |= button.is_some();
            content.push(self.render_part(message, (index, part), look, inner, button, window, cx));
        }
        (content, transcript)
    }

    /// One part of a message (a picture is an album's: [`Self::render_album`]).
    #[allow(clippy::too_many_arguments)]
    fn render_part(
        &self,
        message: &Message,
        (index, part): (usize, &MessagePart),
        look: &Look,
        inner: f32,
        transcript: Option<AnyElement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (ui, id) = (look.ui, message.id.as_str());
        match part {
            MessagePart::Text(spans) => self.render_rich(id, index, spans, look.select, ui, cx),
            MessagePart::Quote(spans) => div()
                .pl(px(9.))
                .border_l_2()
                .border_color(ui.accent)
                .child(self.render_rich(id, index, spans, look.select, ui, cx))
                .into_any_element(),
            MessagePart::Code(_) => self.render_code(index, look, cx),
            MessagePart::Image(spec) => {
                self.render_album(id, &[(index, spec.clone())], inner, window, cx)
            }
            MessagePart::Sticker(spec) => {
                let size = fit(spec.width, spec.height, STICKER_SIZE, STICKER_SIZE);
                match spec.animation {
                    Some(_) => self.media.render_sticker(id, index, spec, size, window, cx),
                    None => self.render_picture_part(id, index, spec, size, window, cx),
                }
            }
            MessagePart::Voice(spec) => self
                .media
                .render_voice(id, index, spec, inner, transcript, cx),
            MessagePart::Video(spec) => self
                .media
                .render_video(id, index, spec, inner, transcript, window, cx),
            MessagePart::File(file) => self.render_file(id, index, file, ui, cx),
            MessagePart::Link(preview) => {
                self.render_link_preview(id, index, preview, inner, window, cx)
            }
            MessagePart::Placeholder(placeholder) => {
                self.render_placeholder(id, index, placeholder, ui, cx)
            }
            MessagePart::Notice(spans) => render_notice(spans, ui),
            MessagePart::Poll(spec) => self.render_poll(id, index, spec, ui, cx),
        }
    }

    /// A code block, highlighted, its text selectable.
    fn render_code(&self, index: usize, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let blocks = look
            .codes
            .iter()
            .find(|(part, _)| *part == index)
            .map(|(_, blocks)| blocks.clone())
            .unwrap_or_default();
        div()
            .min_w_0()
            .py(px(2.))
            .text_size(px(TEXT_SIZE))
            .cursor_text()
            .child(markdown::render_with_selection(
                &blocks,
                look.ui.foreground,
                Theme::get(cx),
                look.select,
            ))
            .into_any_element()
    }

    /// What isn't loaded or isn't known: its icon and its name; the plugin hears a click.
    fn render_placeholder(
        &self,
        message: &str,
        part: usize,
        placeholder: &PlaceholderSpec,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = message.to_string();
        div()
            .id(("fg-placeholder", part))
            .min_h(px(LINE_HEIGHT))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(TEXT_SIZE))
            .text_color(ui.text_muted)
            .cursor_pointer()
            .children(
                placeholder
                    .icon
                    .as_deref()
                    .and_then(|name| plugin_icon(&self.plugin, name, &ui))
                    .map(|icon| icon.render(ui.text_muted)),
            )
            .child(placeholder.text.clone())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.emit(UiEvent::PartClicked((id.clone(), part as u32)), cx)
            }))
            .into_any_element()
    }

    pub(in crate::ui::conversation::view) fn render_quote(
        &self,
        message: &str,
        quote: &MessageQuote,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (message, quoted) = (message.to_string(), quote.message.clone());
        quote_block(quote, ui)
            .mb(px(5.))
            .id(SharedString::from(format!("fg-quote-{message}")))
            .when_some(quoted, |block, quoted| {
                block
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.click_quote(&message, &quoted, cx)
                    }))
            })
            .into_any_element()
    }

    /// Styled text with links and spoilers: a click on a link opens it, on a spoiler lifts it —
    /// a click, not a drag that selects (`select` marks the selection in it and records where it
    /// was laid out).
    pub(in crate::ui::conversation::view) fn render_rich(
        &self,
        message: &str,
        part: usize,
        spans: &[RichSpan],
        select: &Collect,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.open_spoilers.contains(&(message.to_string(), part));
        let (text, runs, links, spoilers) = rich_runs(spans, open, ui);
        let (index, runs) = select.text(&text, runs, Joint::Line, None);
        let addresses = shown_addresses(&text, &links);
        let mut clickable: Vec<std::ops::Range<usize>> = Vec::new();
        let mut targets: Vec<Option<String>> = Vec::new();
        for (range, link) in links {
            clickable.push(range);
            targets.push(Some(link));
        }
        if !open {
            for range in spoilers {
                clickable.push(range);
                targets.push(None);
            }
        }
        let styled = StyledText::new(text)
            .with_default_highlights(&gpui::TextStyle::default(), Vec::new())
            .with_runs(runs);
        let layout = styled.layout().clone();
        let weak = cx.entity().downgrade();
        let message = message.to_string();
        let element = div()
            .text_size(px(TEXT_SIZE))
            .line_height(px(LINE_HEIGHT))
            .cursor_text()
            .child(
                InteractiveText::new(
                    SharedString::from(format!("fg-text-{message}-{part}")),
                    styled,
                )
                .on_click(clickable, move |index, _, cx| {
                    let target = targets.get(index).cloned().flatten();
                    weak.update(cx, |this, cx| {
                        // The press selected (a drag, a double click): not a click on the link.
                        if this.selects_in(&message) {
                            return;
                        }
                        match target {
                            Some(link) => this.click_link(&message, &link, cx),
                            None => {
                                this.open_spoilers.insert((message.clone(), part));
                                cx.notify();
                            }
                        }
                    })
                    .ok();
                })
                // A text link's address, on hover (part 5): where it really goes.
                .tooltip(move |index, _, cx| {
                    let (_, url) = addresses.iter().find(|(range, _)| range.contains(&index))?;
                    Some(crate::base::links::url_tooltip(url, cx))
                }),
            )
            .into_any_element();
        select.wrap(index, &layout, element)
    }

    pub(in crate::ui::conversation::view) fn render_album(
        &self,
        message: &str,
        album: &[(usize, ImageSpec)],
        inner: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let [(part, spec)] = album {
            let size = fit(
                spec.width,
                spec.height,
                inner.min(PHOTO_WIDTH),
                PHOTO_HEIGHT,
            );
            return self.render_picture_part(message, *part, spec, size, window, cx);
        }
        // Two or three in a row, squares cut from the pictures.
        let columns = if album.len() == 2 || album.len() == 4 {
            2
        } else {
            3
        };
        let width = inner.min(PHOTO_WIDTH);
        let side = (width - ALBUM_GAP * (columns - 1) as f32) / columns as f32;
        div()
            .w(px(width))
            .flex()
            .flex_wrap()
            .gap(px(ALBUM_GAP))
            .children(album.iter().map(|(part, spec)| {
                self.render_picture_part(message, *part, spec, (side, side), window, cx)
            }))
            .into_any_element()
    }

    pub(in crate::ui::conversation::view) fn render_picture_part(
        &self,
        message: &str,
        part: usize,
        spec: &ImageSpec,
        size: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let picture = render_picture(spec, size, &self.plugin, cx.entity_id(), window, cx);
        let (click_message, menu_message) = (message.to_string(), message.to_string());
        div()
            .id(SharedString::from(format!("fg-pic-{message}-{part}")))
            .flex_none()
            .cursor_pointer()
            .child(picture)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.click_picture(&click_message, part, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(menu_message.clone(), Some(part), event.position, window, cx)
                }),
            )
            .into_any_element()
    }

    pub(in crate::ui::conversation::view) fn render_file(
        &self,
        message: &str,
        part: usize,
        file: &FileSpec,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let downloaded = file.path.is_some();
        let glyph = if downloaded {
            crate::base::icons::file_icon(&file.name, &ui)
                .render()
                .into_any_element()
        } else {
            icon(IconName::Download, ui.accent_text).into_any_element()
        };
        let size = match file.progress {
            Some(done) => format!(
                "{} / {}",
                file_size((file.size as f64 * f64::from(done.clamp(0., 1.))) as u64),
                file_size(file.size)
            ),
            None => file_size(file.size),
        };
        let (click_message, menu_message) = (message.to_string(), message.to_string());
        div()
            .id(SharedString::from(format!("fg-file-{message}-{part}")))
            .flex()
            .items_center()
            .gap(px(10.))
            .py(px(3.))
            .cursor_pointer()
            .child(
                div()
                    .flex_none()
                    .size(px(FILE_ICON))
                    .rounded(px(9.))
                    .bg(UiColors::tint(ui.accent, 0.16))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph),
            )
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(TEXT_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .child(file.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(size),
                    )
                    .when_some(file.progress, |column, done| {
                        column.child(
                            div()
                                .mt(px(3.))
                                .w(px(140.))
                                .h(px(3.))
                                .rounded_full()
                                .bg(UiColors::tint(ui.foreground, 0.12))
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .bg(ui.accent)
                                        .w(relative(done.clamp(0., 1.))),
                                ),
                        )
                    }),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.click_file(&click_message, part, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(menu_message.clone(), Some(part), event.position, window, cx)
                }),
            )
            .into_any_element()
    }

    pub(in crate::ui::conversation::view) fn render_link_preview(
        &self,
        message: &str,
        part: usize,
        preview: &LinkPreview,
        inner: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let url = preview.url.clone();
        let message_id = message.to_string();
        div()
            .id(SharedString::from(format!("fg-link-{message}-{part}")))
            .my(px(4.))
            .pl(px(10.))
            .pr(px(9.))
            .py(px(6.))
            .rounded(px(ui::RADIUS_SM))
            .border_l_2()
            .border_color(ui.accent)
            .bg(UiColors::tint(ui.accent, 0.09))
            .flex()
            .flex_col()
            .gap(px(2.))
            .cursor_pointer()
            .text_size(px(theme::TEXT_SM))
            .children(preview.site.clone().map(|site| {
                div()
                    .text_color(ui.accent_text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(site)
            }))
            .children(
                preview
                    .title
                    .clone()
                    .map(|title| div().font_weight(FontWeight::SEMIBOLD).child(title)),
            )
            .children(
                preview
                    .description
                    .clone()
                    .map(|text| div().text_color(ui.text_muted).child(text)),
            )
            .children(preview.image.as_ref().map(|spec| {
                let size = fit(
                    spec.width,
                    spec.height,
                    (inner - 21.).min(PHOTO_WIDTH),
                    220.,
                );
                div().mt(px(4.)).child(render_picture(
                    spec,
                    size,
                    &self.plugin,
                    cx.entity_id(),
                    window,
                    cx,
                ))
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.click_link(&message_id, &url, cx)
            }))
            .into_any_element()
    }
}
