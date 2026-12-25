//! A voice message: ▶, its waveform, its length, `→A`.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use flux_media::Playback;
use flux_plugin::api::ui::VoiceSpec;
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, SharedString, canvas, div, fill, point, px, size,
};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::model::conversation::media::{clock, fraction_at, resample};
use crate::ui::conversation::media::{Media, pause_glyph, play_glyph, ring};
use crate::ui::conversation::view::Conversation;

/// ▶ / ⏸.
const BUTTON: f32 = 34.;

const WAVE_HEIGHT: f32 = 26.;

const WAVE_BAR: f32 = 2.;

const WAVE_GAP: f32 = 2.;

/// The widest a voice message is, its text not shown.
pub(in crate::ui::conversation) const VOICE_WIDTH: f32 = 280.;

impl Media {
    /// A voice message's part, up to `width` across.
    pub(in crate::ui::conversation) fn render_voice(
        &self,
        message: &str,
        part: usize,
        spec: &VoiceSpec,
        width: f32,
        transcript_button: Option<AnyElement>,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let current = self.current_voice(message, part);
        let length = Duration::from_secs(spec.duration.into());
        let duration = current
            .map(|voice| voice.player.duration())
            .filter(|duration| !duration.is_zero())
            .unwrap_or(length);
        let position = current.map(|voice| voice.player.position());
        let fraction = position.map_or(0., |position| {
            (position.as_secs_f32() / duration.as_secs_f32().max(0.001)).clamp(0., 1.)
        });
        let failed = self.failed.get(&(message.to_string(), part));
        let time = match (position, failed) {
            (_, Some(error)) => error.to_string(),
            (Some(position), None) => format!("{} / {}", clock(position), clock(duration)),
            (None, None) => clock(length),
        };
        div()
            .id(SharedString::from(format!("fg-voice-{message}-{part}")))
            .w_full()
            .max_w(px(width.min(VOICE_WIDTH)))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(9.))
            .py(px(1.))
            .child(self.voice_button(message, part, spec, ui, cx))
            .child(self.voice_wave(message, part, spec, fraction, ui, cx))
            .child(
                div()
                    .flex_none()
                    .max_w(px(110.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(theme::TEXT_SM))
                    .text_color(match failed.is_some() {
                        true => ui.error,
                        false => ui.text_muted,
                    })
                    .child(div().min_w_0().truncate().child(time))
                    .when(spec.unheard, |details| {
                        details.child(div().flex_none().size(px(6.)).rounded_full().bg(ui.accent))
                    }),
            )
            .children(transcript_button)
            .into_any_element()
    }

    /// ▶, ⏸ while it plays, × in the download's ring.
    fn voice_button(
        &self,
        message: &str,
        part: usize,
        spec: &VoiceSpec,
        ui: UiColors,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let playing = self
            .current_voice(message, part)
            .is_some_and(|voice| voice.player.state() == Playback::Playing);
        let downloaded = self.allowed(spec.path.as_deref(), cx).is_some();
        let downloading = spec.progress.filter(|_| !downloaded);
        let label = ui.accent_label();
        let glyph = if downloading.is_some() {
            icon(IconName::Close, label)
                .size(px(14.))
                .into_any_element()
        } else if playing {
            pause_glyph(13., label).into_any_element()
        } else {
            play_glyph(BUTTON, label)
        };
        let id = message.to_string();
        div()
            .id(SharedString::from(format!(
                "fg-voice-play-{message}-{part}"
            )))
            .relative()
            .flex_none()
            .size(px(BUTTON))
            .rounded_full()
            .bg(ui.accent)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|style| style.opacity(0.9))
            .child(glyph)
            .children(downloading.map(|done| {
                div().absolute().top(px(-3.)).left(px(-3.)).child(ring(
                    BUTTON + 6.,
                    2.,
                    done,
                    ui.accent,
                    ui.divider,
                ))
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.click_voice(&id, part, cx)),
            )
            .into_any_element()
    }

    /// The waveform, played up to `fraction`: a press or a drag on a downloaded one seeks.
    fn voice_wave(
        &self,
        message: &str,
        part: usize,
        spec: &VoiceSpec,
        fraction: f32,
        ui: UiColors,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let downloaded = self.allowed(spec.path.as_deref(), cx).is_some();
        let waveform = spec.waveform.clone();
        let (accent, dim) = (ui.accent, UiColors::tint(ui.text_muted, 0.7));
        let wave_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
        let (down_bounds, move_bounds) = (wave_bounds.clone(), wave_bounds.clone());
        let (down_message, move_message) = (message.to_string(), message.to_string());
        div()
            .id(SharedString::from(format!(
                "fg-voice-wave-{message}-{part}"
            )))
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(WAVE_HEIGHT))
            // The bars in one paint: as boxes they were ~60 more elements to lay out per voice
            // message, every frame something plays in the feed. Sizing from the painted bounds
            // keeps the waveform and trailing `→A` button inside narrow / high-scale bubbles.
            .child(
                canvas(
                    move |bounds, _, _| wave_bounds.set(Some(bounds)),
                    move |bounds, _, window, _| {
                        let avail = f32::from(bounds.size.width);
                        let bars =
                            (((avail + WAVE_GAP) / (WAVE_BAR + WAVE_GAP)).floor() as usize).max(1);
                        let levels = resample(&waveform, bars);
                        let played = (fraction * bars as f32).round() as usize;
                        for (index, level) in levels.iter().enumerate() {
                            let height = px((WAVE_HEIGHT * *level as f32 / 31.).max(2.));
                            let origin = point(
                                bounds.origin.x + px(index as f32 * (WAVE_BAR + WAVE_GAP)),
                                bounds.origin.y + (bounds.size.height - height) / 2.,
                            );
                            let color = if index < played { accent } else { dim };
                            let bar = Bounds::new(origin, size(px(WAVE_BAR), height));
                            window.paint_quad(fill(bar, color).corner_radii(px(1.)));
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .when(downloaded, |wave| {
                wave.cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let Some(at) = fraction_at(down_bounds.get(), event.position.x) else {
                                return;
                            };
                            this.media.seeking = Some((down_message.clone(), part));
                            this.seek_voice(&down_message, part, at, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                        let dragging = event.pressed_button == Some(MouseButton::Left)
                            && this.media.seeking.as_ref() == Some(&(move_message.clone(), part));
                        if let (true, Some(at)) =
                            (dragging, fraction_at(move_bounds.get(), event.position.x))
                        {
                            this.seek_voice(&move_message, part, at, cx);
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, _| this.media.seeking = None),
                    )
            })
            .into_any_element()
    }
}
