use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use flux_media::Playback;
use flux_media::video::VideoOptions;
use flux_plugin::api::ui::{ImageShape, ImageSpec, VideoKind, VideoSpec, VoiceSpec};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ObjectFit, Pixels, SharedString, Window, canvas, div, fill, img, point, px, size,
};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::media::image_memory::Tally;
use crate::media::now_playing;
use crate::plugins::model::conversation::media::{
    CROWD, MIN_TICK, Playing, Video, Voice, Want, clock, fraction_at, resample, select_players,
    video_size,
};
use crate::plugins::services::conversation::media::start_video;
use crate::plugins::ui::conversation::media::{Media, draw_frame, pause_glyph, play_glyph, ring};
use crate::plugins::ui::conversation::view::{Conversation, render_picture, window_active};
use crate::plugins::ui::conversation::view::{PHOTO_HEIGHT, PHOTO_WIDTH};

/// A voice message's ▶ / ⏸.
const VOICE_BUTTON: f32 = 36.;

const WAVE_HEIGHT: f32 = 22.;

const WAVE_BAR: f32 = 2.;

const WAVE_GAP: f32 = 2.;

/// How often a voice message's place is drawn again while it plays: in sight, and out of it
/// (only the status bar's line, by the second).
const VOICE_TICK: Duration = Duration::from_millis(250);

const VOICE_TICK_UNSEEN: Duration = Duration::from_secs(1);

impl Media {
    pub(in crate::plugins::ui::conversation) fn new(plugin: SharedString) -> Self {
        Self {
            plugin,
            sightings: Rc::default(),
            in_sight: true,
            window: None,
            voice: None,
            wanted: None,
            failed: HashMap::new(),
            broken: HashSet::new(),
            played: HashSet::new(),
            seeking: None,
            loud: None,
            loud_paused: false,
            started: HashSet::new(),
            videos: HashMap::new(),
            animations: HashMap::new(),
            orphans: Vec::new(),
            viewer: None,
            changes: None,
            _listen: None,
            ticker: None,
            second: None,
            volume_open: false,
            volume_anchor: Rc::default(),
            volume_track: Rc::default(),
        }
    }

    /// A media file the plugin may play: in its folders, as its pictures.
    pub(in crate::plugins::ui::conversation::media) fn allowed(
        &self,
        path: Option<&str>,
        cx: &mut App,
    ) -> Option<PathBuf> {
        let path = PathBuf::from(path?);
        crate::plugins::images::allowed(&self.plugin, &path, cx).then_some(path)
    }

    pub(in crate::plugins::ui::conversation::media) fn is_loud(
        &self,
        message: &str,
        part: usize,
    ) -> bool {
        self.loud
            .as_ref()
            .is_some_and(|(loud, at)| loud == message && *at == part)
    }

    pub(in crate::plugins::ui::conversation::media) fn current_voice(
        &self,
        message: &str,
        part: usize,
    ) -> Option<&Voice> {
        self.voice
            .as_ref()
            .filter(|voice| voice.message == message && voice.part == part)
    }

    /// The conversation goes (its tab closed while something plays): the players stop, their
    /// last frames leave the windows' atlases.
    pub(in crate::plugins::ui::conversation) fn release_all(&mut self, cx: &mut App) {
        for (_, video) in self.videos.drain() {
            video.release(cx);
        }
        for (_, playing) in self.animations.drain() {
            playing.release(cx);
        }
        for (_, playing) in self.orphans.drain(..) {
            playing.release(cx);
        }
    }

    /// A message left the feed: its animations' players wait for one put in its place.
    pub(in crate::plugins::ui::conversation) fn message_removed(&mut self, message: &str) {
        let frame = self.sightings.frame.get();
        let keys: Vec<String> = self
            .animations
            .keys()
            .filter(|key| key.rsplit_once('/').is_some_and(|(of, _)| of == message))
            .cloned()
            .collect();
        for key in keys {
            if let Some(playing) = self.animations.remove(&key) {
                self.orphans.push((frame, playing));
            }
        }
    }

    /// A frame begins (the conversation is drawn): whether it is in sight; the players of what
    /// was on screen in the last frame start, the others go; the frames' timer follows.
    pub(in crate::plugins::ui::conversation) fn begin_frame(
        &mut self,
        shown: bool,
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) {
        self.in_sight = shown && window_active(window);
        self.window = Some(window.window_handle());
        let last = self.sightings.frame.get();
        self.sightings.frame.set(last + 1);
        self.sightings.next.set(0);
        let wants = std::mem::take(&mut *self.sightings.wants.borrow_mut());
        // The round message with sound is the one `loud` names now (a click may have changed
        // it since the element was drawn).
        let loud_key = self
            .loud
            .as_ref()
            .map(|(message, part)| format!("{message}/{part}"));
        let wanted: Vec<(u64, String, Want)> = wants
            .into_iter()
            .map(|(key, (order, want))| {
                let want = match want {
                    Want::Video { path, .. } => Want::Video {
                        loud: Some(&key) == loud_key.as_ref(),
                        path,
                    },
                    other => other,
                };
                (key, (order, want))
            })
            .filter(|(key, (_, want))| self.plays(key, want, last))
            .map(|(key, (order, want))| (order, key, want))
            .collect();
        let keep = select_players(wanted);
        // What isn't wanted any more goes (a video's decoder with it) — not the round message
        // with sound: it plays on out of sight (the bar's ⏭ may start one far up the feed).
        let gone: Vec<String> = self
            .videos
            .iter()
            .filter(|(key, video)| match keep.get(*key) {
                Some(Want::Video { loud, .. }) => *loud != video.loud,
                _ => !(video.loud && Some(*key) == loud_key.as_ref()),
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in gone {
            if let Some(video) = self.videos.remove(&key) {
                video.release(cx);
            }
        }
        let gone: Vec<String> = self
            .animations
            .keys()
            .filter(|key| !keep.contains_key(*key))
            .cloned()
            .collect();
        for key in gone {
            if let Some(playing) = self.animations.remove(&key) {
                playing.release(cx);
            }
        }
        for (key, want) in keep {
            match want {
                Want::Video { path, loud } if !self.videos.contains_key(&key) => {
                    self.open_video(&key, &path, loud, cx);
                }
                Want::Animation { path, looped } if !self.animations.contains_key(&key) => {
                    if let Some(at) = self.orphans.iter().position(|(_, p)| p.path == path) {
                        let (_, playing) = self.orphans.swap_remove(at);
                        self.animations.insert(key, playing);
                        continue;
                    }
                    match Playing::open(&path, looped, cx) {
                        Ok(playing) => {
                            self.animations.insert(key, playing);
                        }
                        Err(error) => {
                            log::warn!("animation {}: {error}", path.display());
                            self.broken.insert(key);
                        }
                    }
                }
                _ => {}
            }
        }
        let frame = self.sightings.frame.get();
        let (orphans, gone) = std::mem::take(&mut self.orphans)
            .into_iter()
            .partition(|(left, _)| left + 1 >= frame);
        self.orphans = orphans;
        for (_, playing) in gone {
            playing.release(cx);
        }
        self.schedule(shown, cx);
    }

    /// Whether a media element drawn in the last frame (`last`) has its player: a round message
    /// with sound wherever it is drawn; the rest only on screen — a video while in sight, an
    /// animation out of sight too (frozen on its frame: dropped, it would start again from the
    /// picture under it when the window is back).
    pub(in crate::plugins::ui::conversation::media) fn plays(
        &self,
        key: &str,
        want: &Want,
        last: u64,
    ) -> bool {
        let on_screen = || self.sightings.on_screen(key, last);
        !self.broken.contains(key)
            && match want {
                Want::Video { loud: true, .. } => true,
                Want::Video { .. } => self.in_sight && on_screen(),
                Want::Animation { .. } => on_screen(),
            }
    }

    /// Opens a video of the feed: without sound and looped, or with sound from the start.
    pub(in crate::plugins::ui::conversation::media) fn open_video(
        &mut self,
        key: &str,
        path: &Path,
        loud: bool,
        cx: &mut Context<Conversation>,
    ) {
        let options = VideoOptions {
            muted: !loud,
            looped: !loud,
        };
        let (speed, volume) = (now_playing::speed(cx), now_playing::gain(cx));
        let opened = start_video(path, options, loud, speed, volume);
        match opened {
            Ok(player) => {
                let changes = self.listen(cx);
                player.on_change(move || {
                    changes.unbounded_send(()).ok();
                });
                self.videos.insert(
                    key.to_string(),
                    Video {
                        player,
                        frame: None,
                        loud,
                    },
                );
            }
            Err(error) => {
                log::warn!("video {}: {error}", path.display());
                self.broken.insert(key.to_string());
            }
        }
    }

    /// The channel the players' changes come through (made once).
    pub(in crate::plugins::ui::conversation::media) fn listen(
        &mut self,
        cx: &mut Context<Conversation>,
    ) -> mpsc::UnboundedSender<()> {
        if let Some(changes) = &self.changes {
            return changes.clone();
        }
        let (sender, mut receiver) = mpsc::unbounded::<()>();
        self._listen = Some(cx.spawn(async move |this, cx| {
            while receiver.next().await.is_some() {
                // A burst of changes is one.
                while receiver.try_recv().is_ok() {}
                if this.update(cx, |this, cx| this.media_changed(cx)).is_err() {
                    break;
                }
            }
        }));
        self.changes = Some(sender.clone());
        sender
    }

    /// The frames' timer at the rate of what plays; none — nothing plays.
    pub(in crate::plugins::ui::conversation::media) fn schedule(
        &mut self,
        shown: bool,
        cx: &mut Context<Conversation>,
    ) {
        let mut step: Option<Duration> = None;
        let mut take = |each: Duration| {
            let each = each.max(MIN_TICK);
            step = Some(step.map_or(each, |step| step.min(each)));
        };
        for video in self.videos.values() {
            if video.player.state() == Playback::Playing {
                // At half the interval: polled at the interval itself, about one frame in nine
                // is missed.
                take(video.player.frame_interval() / 2);
            }
        }
        if let Some(each) = self.animations_step() {
            take(each);
        }
        if self
            .voice
            .as_ref()
            .is_some_and(|voice| voice.player.state() == Playback::Playing)
        {
            take(if shown { VOICE_TICK } else { VOICE_TICK_UNSEEN });
        }
        let Some(step) = step else {
            self.ticker = None;
            return;
        };
        if self.ticker.as_ref().is_some_and(|(each, _)| *each == step) {
            return;
        }
        let window = self.window;
        self.ticker = Some((
            step,
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(step).await;
                    // The window's own activity: a minimized one draws no frames to tell it.
                    let active = window
                        .and_then(|window| {
                            cx.update_window(window, |_, window, _| window_active(window))
                                .ok()
                        })
                        .unwrap_or(true);
                    if this
                        .update(cx, |this, cx| this.media_tick(active, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }),
        ));
    }

    /// The step the animations ask the frames' timer for; none — none plays, or they are out of
    /// sight (frozen on their frames: no ticks, no redraws).
    pub(in crate::plugins::ui::conversation::media) fn animations_step(
        &mut self,
    ) -> Option<Duration> {
        // Many at once: every other frame each (each frame of an animation is a new texture,
        // and every tick redraws the window).
        let playing = self
            .animations
            .values()
            .filter(|playing| !playing.done)
            .count();
        let stride = if playing >= CROWD { 2 } else { 1 };
        let mut step: Option<Duration> = None;
        for playing in self.animations.values_mut() {
            playing.stride = stride;
            if self.in_sight && !playing.done {
                step = Some(step.map_or(playing.step(), |step| step.min(playing.step())));
            }
        }
        step
    }

    // --- Drawing ---

    /// A voice message's part, `width` wide at most, with an optional trailing `→A` button.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::plugins::ui::conversation) fn render_voice(
        &self,
        message: &str,
        part: usize,
        spec: &VoiceSpec,
        outgoing: bool,
        width: f32,
        transcript_button: Option<AnyElement>,
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let _ = (outgoing, window);
        let ui = Theme::ui(cx);
        let current = self.current_voice(message, part);
        let playing = current.is_some_and(|voice| voice.player.state() == Playback::Playing);
        let length = Duration::from_secs(spec.duration.into());
        let duration = current
            .map(|voice| voice.player.duration())
            .filter(|duration| !duration.is_zero())
            .unwrap_or(length);
        let position = current.map(|voice| voice.player.position());
        let fraction = position.map_or(0., |position| {
            (position.as_secs_f32() / duration.as_secs_f32().max(0.001)).clamp(0., 1.)
        });
        let downloaded = self.allowed(spec.path.as_deref(), cx).is_some();
        let downloading = !downloaded && spec.progress.is_some();
        let failed = self.failed.get(&(message.to_string(), part)).cloned();

        let glyph = if downloading {
            icon(IconName::Close, ui.on_accent)
                .size(px(14.))
                .into_any_element()
        } else if playing {
            pause_glyph(14., ui.on_accent).into_any_element()
        } else {
            play_glyph(VOICE_BUTTON, ui.on_accent)
        };
        let button_message = message.to_string();
        let button = div()
            .id(SharedString::from(format!(
                "fg-voice-play-{message}-{part}"
            )))
            .relative()
            .flex_none()
            .size(px(VOICE_BUTTON))
            .rounded_full()
            .bg(ui.accent)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|style| style.opacity(0.9))
            .child(glyph)
            .children(spec.progress.filter(|_| downloading).map(|done| {
                div().absolute().top(px(-3.)).left(px(-3.)).child(ring(
                    VOICE_BUTTON + 6.,
                    2.,
                    done,
                    ui.accent,
                    ui.divider,
                ))
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.click_voice(&button_message, part, cx)
            }));

        let has_transcript_button = transcript_button.is_some();
        let waveform = spec.waveform.clone();
        let dim = UiColors::tint(ui.foreground, 0.28);
        let accent = ui.accent;
        let wave_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
        let (down_bounds, move_bounds) = (wave_bounds.clone(), wave_bounds.clone());
        let (down_message, move_message) = (message.to_string(), message.to_string());
        let wave = div()
            .id(SharedString::from(format!(
                "fg-voice-wave-{message}-{part}"
            )))
            .relative()
            .w_full()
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
            });

        let time = match (position, &failed) {
            (_, Some(error)) => error.to_string(),
            (Some(position), None) => format!("{} / {}", clock(position), clock(duration)),
            (None, None) => clock(length),
        };
        let details = div()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(16.))
            .text_size(px(theme::TEXT_XS))
            .text_color(if failed.is_some() {
                ui.error
            } else {
                ui.text_muted
            })
            .child(div().whitespace_nowrap().child(time))
            .when(spec.unheard, |details| {
                details.child(div().flex_none().size(px(6.)).rounded_full().bg(ui.accent))
            });

        div()
            .id(SharedString::from(format!("fg-voice-{message}-{part}")))
            .w_full()
            .max_w(px(width.min(280.)))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(if has_transcript_button { 8. } else { 10. }))
            .py(px(2.))
            .child(button)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(wave)
                    .child(details),
            )
            .children(transcript_button)
            .into_any_element()
    }

    /// A video's part: a GIF, a round message, a video; `width` — the bubble's inner width.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::plugins::ui::conversation) fn render_video(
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
        let downloading = path.is_none() && spec.poster.progress.is_some();
        let plays_by_itself =
            spec.kind != VideoKind::Video && (spec.autoplay || self.started.contains(&key));
        if let Some(path) = &path
            && (plays_by_itself || loud)
        {
            self.sightings.want(
                &key,
                Want::Video {
                    path: path.clone(),
                    loud,
                },
            );
        }
        let video = self.videos.get(&key);
        let playing = video.is_some_and(|video| video.player.state() == Playback::Playing);
        let radius = if round {
            px(size.0 / 2.)
        } else {
            px(crate::plugins::ui::conversation::view::PICTURE_RADIUS)
        };
        let picture = match video.and_then(|video| video.frame.as_ref()) {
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
        let shade = |alpha: f32| gpui::black().opacity(alpha);
        let failed = self.failed.get(&(message.to_string(), part)).cloned();
        // ▶ where a click plays: a video, a GIF or a round message that doesn't play by itself.
        let play = !downloading && !playing && (spec.kind == VideoKind::Video || !plays_by_itself)
            || (loud && !playing);
        let center = if downloading {
            Some(
                div()
                    .relative()
                    .size(px(44.))
                    .rounded_full()
                    .bg(shade(0.45))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(IconName::Close, gpui::white()).size(px(16.)))
                    .child(div().absolute().inset_0().child(ring(
                        44.,
                        2.5,
                        spec.poster.progress.unwrap_or(0.),
                        gpui::white(),
                        shade(0.2),
                    )))
                    .into_any_element(),
            )
        } else if play {
            let side = (size.0.min(size.1) * 0.28).clamp(32., 48.);
            Some(
                div()
                    .size(px(side))
                    .rounded_full()
                    .bg(shade(0.45))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(play_glyph(side, gpui::white()))
                    .into_any_element(),
            )
        } else {
            None
        };
        let length = Duration::from_secs(spec.duration.into());
        let label = match spec.kind {
            VideoKind::Gif => tr("GIF").to_string(),
            VideoKind::Video => clock(length),
            VideoKind::Round => match video.filter(|_| loud) {
                Some(video) => format!(
                    "{} / {}",
                    clock(video.player.position()),
                    clock(
                        Some(video.player.duration())
                            .filter(|duration| !duration.is_zero())
                            .unwrap_or(length)
                    )
                ),
                None => clock(length),
            },
        };
        let label = match &failed {
            Some(error) => error.to_string(),
            None => label,
        };
        let pill = div()
            .h(px(18.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded_full()
            .bg(shade(0.55))
            .text_size(px(theme::TEXT_XS))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(gpui::white())
            .whitespace_nowrap()
            .child(label)
            .when(round && spec.unheard, |pill| {
                pill.child(div().size(px(6.)).rounded_full().bg(ui.accent))
            });
        let pill = match round {
            true => div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px((size.1 * 0.08).max(6.)))
                .flex()
                .justify_center()
                .child(pill),
            false => div().absolute().top(px(6.)).left(px(6.)).child(pill),
        };
        // A round message with sound: its progress around it.
        let progress = video.filter(|_| loud).map(|video| {
            let duration = video.player.duration().as_secs_f32().max(0.001);
            let done = (video.player.position().as_secs_f32() / duration).clamp(0., 1.);
            div().absolute().top(px(-4.)).left(px(-4.)).child(ring(
                size.0 + 8.,
                3.,
                done,
                ui.accent,
                ui.divider,
            ))
        });
        let (click_message, menu_message) = (message.to_string(), message.to_string());
        div()
            .id(SharedString::from(format!("fg-video-{message}-{part}")))
            .relative()
            .flex_none()
            .w(px(size.0))
            .h(px(size.1))
            .cursor_pointer()
            .child(
                div()
                    .size_full()
                    .rounded(radius)
                    .overflow_hidden()
                    .child(picture),
            )
            .children(progress)
            .children(center.map(|center| {
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(center)
            }))
            .child(pill)
            .child(self.sighting(&key, cx))
            .children(
                transcript_button
                    .filter(|_| round)
                    .map(|button| div().absolute().right(px(4.)).bottom(px(4.)).child(button)),
            )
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
            )
            .into_any_element()
    }

    /// An animated sticker of a message (`spec.animation` is there): a click and the menu as a
    /// picture's.
    pub(in crate::plugins::ui::conversation) fn render_sticker(
        &self,
        message: &str,
        part: usize,
        spec: &ImageSpec,
        size: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let animation = self.render_animation(&format!("{message}/{part}"), spec, size, window, cx);
        let (click_message, menu_message) = (message.to_string(), message.to_string());
        div()
            .id(SharedString::from(format!("fg-pic-{message}-{part}")))
            .flex_none()
            .cursor_pointer()
            .child(animation)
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

    /// A picture with its animation (an FXA file), named by `key` among the conversation's media:
    /// a message's sticker, an item of the field's panel. Without an animation — the picture.
    pub(in crate::plugins::ui::conversation) fn render_animation(
        &self,
        key: &str,
        spec: &ImageSpec,
        size: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        let path = spec
            .animation
            .as_ref()
            .and_then(|animation| self.allowed(Some(&animation.path), cx));
        if let (Some(animation), Some(path)) = (&spec.animation, &path) {
            self.sightings.want(
                key,
                Want::Animation {
                    path: path.clone(),
                    looped: animation.looped,
                },
            );
        }
        // Until its own player starts, a removed message's one with the same file (the message
        // sent: its new id).
        let orphan = || {
            let path = path.as_ref()?;
            let (_, playing) = self.orphans.iter().find(|(_, p)| p.path == *path)?;
            Some(playing)
        };
        let picture = match self
            .animations
            .get(key)
            .or_else(orphan)
            .and_then(|playing| playing.image.clone())
        {
            Some(image) => img(image)
                .w(px(size.0))
                .h(px(size.1))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            // Until its first frame is read: the picture.
            None => render_picture(spec, size, &self.plugin, cx.entity_id(), window, cx),
        };
        div()
            .relative()
            .flex_none()
            .w(px(size.0))
            .h(px(size.1))
            .child(picture)
            .child(self.sighting(key, cx))
            .into_any_element()
    }

    /// A GIF of the field's panel, named by `key`: its MP4 (`path`) looped without sound while on
    /// screen, the poster until then.
    #[allow(dead_code)] // The field's panel draws its GIFs with it (`panel.rs`).
    pub(in crate::plugins::ui::conversation) fn render_gif(
        &self,
        key: &str,
        path: Option<&str>,
        poster: &ImageSpec,
        size: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Conversation>,
    ) -> AnyElement {
        if let Some(path) = self.allowed(path, cx) {
            self.sightings.want(key, Want::Video { path, loud: false });
        }
        let radius = px(crate::plugins::ui::conversation::view::PICTURE_RADIUS);
        let picture = match self.videos.get(key).and_then(|video| video.frame.as_ref()) {
            Some(frame) => draw_frame(frame, size, radius, false),
            None => render_picture(poster, size, &self.plugin, cx.entity_id(), window, cx),
        };
        div()
            .relative()
            .flex_none()
            .w(px(size.0))
            .h(px(size.1))
            .rounded(radius)
            .overflow_hidden()
            .child(picture)
            .child(self.sighting(key, cx))
            .into_any_element()
    }

    /// An empty element over a media element that records, as it is laid out, whether it is on
    /// screen — within the area it is clipped to (the feed's, the panel's); a change brings the
    /// next frame, which starts or stops its player.
    fn sighting(&self, key: &str, cx: &mut Context<Conversation>) -> impl IntoElement + use<> {
        let sightings = self.sightings.clone();
        let key = key.to_string();
        let view = cx.entity_id();
        canvas(
            move |bounds, window, cx| {
                let clip = window.content_mask().bounds;
                let on_screen = bounds.intersects(&clip);
                if sightings.record(&key, on_screen) {
                    cx.defer(move |cx| cx.notify(view));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

impl Media {
    /// The frames of its videos and animations (those of removed messages too).
    pub(in crate::plugins::ui::conversation::media) fn count_images(&self, tally: &mut Tally) {
        for video in self.videos.values() {
            video.count_images(tally);
        }
        for playing in self.animations.values() {
            playing.count_images(tally);
        }
        for (_, playing) in &self.orphans {
            playing.count_images(tally);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::services::conversation::media::tests::animation_file;
    #[test]
    fn animations_out_of_sight_freeze_on_their_frames() {
        let path = animation_file("frozen", 3);
        let mut media = Media::new("flux.fluxgram".into());
        media
            .animations
            .insert("m1/0".into(), Playing::first(&path, true).unwrap());
        assert_eq!(media.animations_step(), Some(Duration::from_millis(40)));
        media.in_sight = false;
        assert_eq!(media.animations_step(), None, "no ticks");
        assert!(media.animations["m1/0"].image.is_some(), "the frame stays");
        // What is on screen keeps its player out of sight: an animation, not a video.
        media.sightings.frame.set(1);
        media.sightings.record("m1/0", true);
        let animation = Want::Animation {
            path: path.clone(),
            looped: true,
        };
        let video = Want::Video {
            path: path.clone(),
            loud: false,
        };
        assert!(media.plays("m1/0", &animation, 1));
        assert!(!media.plays("m1/0", &video, 1));
        assert!(!media.plays("m2/0", &animation, 1), "not on screen");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn a_removed_messages_animations_wait_for_its_successor() {
        let path = animation_file("orphans", 2);
        let mut media = Media::new("flux.fluxgram".into());
        for key in ["m1/0", "m1/2", "m10/0"] {
            let playing = Playing::first(&path, false).unwrap();
            media.animations.insert(key.into(), playing);
        }
        media.message_removed("m1");
        assert_eq!(media.orphans.len(), 2);
        assert_eq!(media.animations.keys().collect::<Vec<_>>(), vec!["m10/0"]);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn the_frames_playing_count_with_the_ones_read_ahead() {
        let path = animation_file("count", 3);
        let mut media = Media::new("flux.fluxgram".into());
        let playing = Playing::first(&path, true).unwrap();
        *playing.next.lock().unwrap() = Some(Ok((1, vec![0; 32])));
        media.animations.insert("m1/0".into(), playing);
        let orphan = Playing::first(&path, false).unwrap();
        media.orphans.push((1, orphan));
        let mut tally = Tally::default();
        media.count_images(&mut tally);
        let facts = tally
            .facts(crate::media::image_memory::ImageCache::PluginMedia)
            .unwrap();
        // Two first frames of 4×2 pixels and one frame read ahead.
        assert_eq!((facts.images, facts.bytes), (2, 32 + 32 + 32));
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}
