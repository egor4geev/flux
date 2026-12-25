//! A video in the feed: a GIF, a round message, a video.

use std::time::Duration;

use flux_media::Playback;
use flux_plugin::api::ui::{ImageShape, VideoKind, VideoSpec};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, MouseButton, MouseDownEvent, SharedString, Window, div, px,
};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::model::conversation::media::{Want, clock, video_size};
use crate::ui::conversation::media::{Media, draw_frame, play_glyph, ring};
use crate::ui::conversation::view::{
    Conversation, PHOTO_HEIGHT, PHOTO_WIDTH, picture_pill, render_picture,
};

/// The most a ▶ in the middle of a video takes, and the download's ring there.
const CENTER: f32 = 42.;

/// The ring around a round message: its line, and how far from the picture it is.
const RING: f32 = 3.;

impl Media {
    /// A video's part: a GIF, a round message, a video; `width` — the bubble's inner width.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::conversation) fn render_video(
        &self,
        message: &str,
        part: usize,
        spec: &VideoSpec,
        width: f32,
        transcript_button: Option<AnyElement>,
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let key = format!("{message}/{part}");
        let round = spec.kind == VideoKind::Round;
        let loud = self.is_loud(message, part);
        let size = video_size(spec, loud, width, PHOTO_WIDTH, PHOTO_HEIGHT);
        let path = self.allowed(spec.path.as_deref(), cx);
        let downloaded = path.is_some();
        let plays_by_itself =
            spec.kind != VideoKind::Video && (spec.autoplay || self.started.contains(&key));
        if let Some(path) = path
            && (plays_by_itself || loud)
        {
            self.sightings.want(&key, Want::Video { path, loud });
        }
        let playing =
            (self.videos.get(&key)).is_some_and(|video| video.player.state() == Playback::Playing);
        // ▶ where a click plays: a video, a GIF or a round message that doesn't play by itself.
        let play = !playing && (loud || spec.kind == VideoKind::Video || !plays_by_itself);
        let center = match spec.poster.progress.filter(|_| !downloaded) {
            Some(done) => Some(download_ring(done)),
            None => play.then(|| play_circle(size)),
        };
        let label = match (self.failed.get(&(message.to_string(), part)), spec.kind) {
            (Some(error), _) => Some(error.to_string()),
            (None, VideoKind::Gif) => Some(tr("GIF").to_string()),
            (None, VideoKind::Video) => Some(clock(Duration::from_secs(spec.duration.into()))),
            (None, VideoKind::Round) => None,
        };
        let (click_message, menu_message) = (message.to_string(), message.to_string());
        let picture = div()
            .id(SharedString::from(format!("fg-video-{message}-{part}")))
            .relative()
            .flex_none()
            .w(px(size.0))
            .h(px(size.1))
            .cursor_pointer()
            .child(self.video_picture(&key, spec, size, window, cx))
            .children(self.round_ring(&key, size, round && loud, ui))
            .children(center.map(|center| {
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(center)
            }))
            .children(label.map(picture_pill))
            .child(self.sighting(&key, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.click_video(&click_message, part, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_menu(menu_message.clone(), Some(part), event.position, window, cx)
                }),
            );
        if !round {
            return div().py(px(2.)).child(picture).into_any_element();
        }
        div()
            .w(px(size.0))
            .flex()
            .flex_col()
            .child(picture)
            .child(self.round_foot(&key, spec, loud, transcript_button, ui))
            .into_any_element()
    }

    /// The frame it plays, or its poster.
    fn video_picture(
        &self,
        key: &str,
        spec: &VideoSpec,
        size: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let round = spec.kind == VideoKind::Round;
        let radius = match round {
            true => px(size.0 / 2.),
            false => px(crate::ui::conversation::view::PICTURE_RADIUS),
        };
        let frame = self.videos.get(key).and_then(|video| video.frame.as_ref());
        let picture = match frame {
            Some(frame) => draw_frame(frame, size, radius, round),
            None => {
                let mut poster = spec.poster.clone();
                // The pill, ▶ and the download are drawn here.
                poster.label = None;
                poster.play = false;
                poster.progress = None;
                if round {
                    poster.shape = ImageShape::Circle;
                }
                render_picture(&poster, size, &self.plugin, cx.entity_id(), window, cx)
            }
        };
        div()
            .size_full()
            .rounded(radius)
            .overflow_hidden()
            .child(picture)
            .into_any_element()
    }

    /// Around a round message that plays with sound: how much of it is heard.
    fn round_ring(
        &self,
        key: &str,
        size: (f32, f32),
        loud: bool,
        ui: UiColors,
    ) -> Option<impl IntoElement> {
        let video = self.videos.get(key).filter(|_| loud)?;
        let duration = video.player.duration().as_secs_f32().max(0.001);
        let done = (video.player.position().as_secs_f32() / duration).clamp(0., 1.);
        Some(div().absolute().top(px(-RING)).left(px(-RING)).child(ring(
            size.0 + 2. * RING,
            RING,
            done,
            ui.accent,
            UiColors::tint(ui.accent, 0.25),
        )))
    }

    /// Under a round message: its length (how much is heard of it, while it plays with sound), a
    /// dot on one not heard yet, `→A`.
    fn round_foot(
        &self,
        key: &str,
        spec: &VideoSpec,
        loud: bool,
        transcript_button: Option<AnyElement>,
        ui: UiColors,
    ) -> AnyElement {
        let length = Duration::from_secs(spec.duration.into());
        let label = match self.videos.get(key).filter(|_| loud) {
            Some(video) => {
                let duration = Some(video.player.duration()).filter(|length| !length.is_zero());
                format!(
                    "{} / {}",
                    clock(video.player.position()),
                    clock(duration.unwrap_or(length))
                )
            }
            None => clock(length),
        };
        div()
            .pt(px(3.))
            .min_h(px(27.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(label)
            .when(spec.unheard, |foot| {
                foot.child(div().size(px(6.)).rounded_full().bg(ui.accent))
            })
            .children(transcript_button)
            .into_any_element()
    }
}

/// × in the ring of a download.
fn download_ring(done: f32) -> AnyElement {
    let shade = |alpha: f32| gpui::black().opacity(alpha);
    div()
        .relative()
        .size(px(CENTER))
        .rounded_full()
        .bg(shade(0.5))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(IconName::Close, gpui::white()).size(px(16.)))
        .child(
            div()
                .absolute()
                .inset_0()
                .child(ring(CENTER, 2.5, done, gpui::white(), shade(0.2))),
        )
        .into_any_element()
}

/// ▶ in the middle of a video `size` big.
fn play_circle(size: (f32, f32)) -> AnyElement {
    let side = (size.0.min(size.1) * 0.4).clamp(26., CENTER);
    div()
        .size(px(side))
        .rounded_full()
        .bg(gpui::black().opacity(0.5))
        .flex()
        .items_center()
        .justify_center()
        .child(play_glyph(side, gpui::white()))
        .into_any_element()
}
