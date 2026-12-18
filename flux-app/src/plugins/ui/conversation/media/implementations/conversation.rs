use std::path::Path;
use std::time::{Duration, Instant};

use flux_media::Playback;
use flux_media::voice::VoicePlayer;
use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{MessagePart, VideoKind};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, MouseButton, MouseDownEvent, MouseMoveEvent,
    SharedString, Window, canvas, div, fill, point, px, relative, size,
};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::i18n::tr;
use crate::media::image_memory::Tally;
use crate::media::image_popup::{MediaItem, VideoItem};
use crate::media::image_view::ImageSource;
use crate::media::now_playing;
use crate::plugins::ui::conversation::media::{
    NowPlaying, Video, Voice, WaitingViewer, clock, knob_at, next_speed, pause_glyph, play_glyph,
    short_error, speed_pill, step_in,
};
use crate::plugins::ui::conversation::view::Conversation;

/// The playing bar over the feed, its buttons and its line of progress.
const BAR_HEIGHT: f32 = 36.;

const BAR_BUTTON: f32 = 26.;

const BAR_LINE: f32 = 2.;

/// The volume's slider under its icon.
const VOLUME_WIDTH: f32 = 120.;

pub(in crate::plugins::ui::conversation::media) const VOLUME_KNOB: f32 = 12.;

impl Conversation {
    /// Its media's decoded frames (the memory report).
    pub(crate) fn count_images(&self, tally: &mut Tally) {
        self.media.count_images(tally);
    }

    // --- Voice messages ---

    /// ▶ / ⏸ of a voice part: the one played pauses or goes on; another one plays from its start
    /// (one not downloaded asks the plugin, and a click while it downloads cancels).
    pub(in crate::plugins::ui::conversation::media) fn click_voice(
        &mut self,
        message: &str,
        part: usize,
        cx: &mut Context<Self>,
    ) {
        let key = (message.to_string(), part);
        self.media.failed.remove(&key);
        if let Some(voice) = self.media.current_voice(message, part) {
            match voice.player.state() {
                Playback::Playing => voice.player.pause(),
                Playback::Paused | Playback::Ended => self.play_voice(cx),
            }
            return self.media_changed(cx);
        }
        let Some(MessagePart::Voice(spec)) = self
            .messages
            .get(message)
            .and_then(|found| found.parts.get(part))
            .cloned()
        else {
            return;
        };
        match self.media.allowed(spec.path.as_deref(), cx) {
            Some(path) => self.start_voice(message, part, &path, None, true, cx),
            None => {
                // The plugin downloads it; pressed again while it does — it cancels.
                self.media.wanted =
                    match spec.progress.is_some() && self.media.wanted == Some(key.clone()) {
                        true => None,
                        false => Some(key),
                    };
                self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
                cx.notify();
            }
        }
    }

    /// Opens a voice part's file and plays it (or only goes to `at`, a share of its length).
    fn start_voice(
        &mut self,
        message: &str,
        part: usize,
        path: &Path,
        at: Option<f32>,
        play: bool,
        cx: &mut Context<Self>,
    ) {
        // The one that played stops (its sound device closes).
        self.media.voice = None;
        self.media.wanted = None;
        let player = match VoicePlayer::open(path) {
            Ok(player) => player,
            Err(error) => {
                log::warn!("voice message {}: {error}", path.display());
                self.media
                    .failed
                    .insert((message.to_string(), part), short_error(&error));
                now_playing::clear(cx.entity_id(), cx);
                return cx.notify();
            }
        };
        player.set_speed(now_playing::speed(cx));
        player.set_volume(now_playing::gain(cx));
        let changes = self.media.listen(cx);
        player.on_change(move || {
            changes.unbounded_send(()).ok();
        });
        if let Some(at) = at {
            player.seek(player.duration().mul_f32(at.clamp(0., 1.)));
        }
        let who = self.who(message);
        self.media.voice = Some(Voice {
            message: message.to_string(),
            part,
            who,
            player,
        });
        now_playing::set(cx.entity().downgrade(), cx);
        if play {
            self.play_voice(cx);
        }
        self.media_changed(cx);
    }

    /// The author of what plays, as the bar and the status line name it: in a one-to-one chat
    /// (no author on the message) the chat's name.
    fn who(&self, message: &str) -> SharedString {
        let unnamed = || {
            self.title
                .clone()
                .unwrap_or_else(|| tr("Voice message").into())
        };
        match self.messages.get(message) {
            Some(found) if found.outgoing => tr("You").into(),
            Some(found) => found
                .author
                .as_ref()
                .map(|author| SharedString::from(author.name.clone()))
                .unwrap_or_else(unnamed),
            None => unnamed(),
        }
    }

    /// The current voice message plays; its first play since it was put goes to the plugin.
    fn play_voice(&mut self, cx: &mut Context<Self>) {
        let Some(voice) = &self.media.voice else {
            return;
        };
        let key = (voice.message.clone(), voice.part);
        if let Err(error) = voice.player.play() {
            log::warn!("voice message: {error}");
            self.media.failed.insert(key, short_error(&error));
            return;
        }
        // Whatever played with sound pauses: a round one goes back to its small loop.
        self.quiet_round(cx);
        if self.media.played.insert(key.clone()) {
            self.emit(UiEvent::MediaPlayed((key.0, key.1 as u32)), cx);
        }
    }

    /// A click or a drag on a waveform: the voice there goes to `at` (a share of its length),
    /// playing or not; another downloaded one becomes the current one, paused there.
    pub(in crate::plugins::ui::conversation::media) fn seek_voice(
        &mut self,
        message: &str,
        part: usize,
        at: f32,
        cx: &mut Context<Self>,
    ) {
        if let Some(voice) = self.media.current_voice(message, part) {
            voice
                .player
                .seek(voice.player.duration().mul_f32(at.clamp(0., 1.)));
            return self.media_changed(cx);
        }
        let path = match self
            .messages
            .get(message)
            .and_then(|found| found.parts.get(part))
        {
            Some(MessagePart::Voice(spec)) => self.media.allowed(spec.path.as_deref(), cx),
            _ => None,
        };
        if let Some(path) = path {
            self.start_voice(message, part, &path, Some(at), false, cx);
        }
    }

    /// The bar's speed: 1× → 1.5× → 2× → 1×, for every voice and round message from now on.
    fn cycle_speed(&mut self, cx: &mut Context<Self>) {
        let next = next_speed(now_playing::speed(cx));
        now_playing::set_speed(next, cx);
        if let Some(voice) = &self.media.voice {
            voice.player.set_speed(next);
        }
        if let Some(video) = self.loud_video() {
            video.player.set_speed(next);
        }
        cx.notify();
    }

    /// The bar's volume slider: 0.0–1.0, for every voice and round message from now on.
    fn set_volume(&mut self, volume: f32, cx: &mut Context<Self>) {
        now_playing::set_volume(volume, cx);
        let gain = now_playing::gain(cx);
        if let Some(voice) = &self.media.voice {
            voice.player.set_volume(gain);
        }
        if let Some(video) = self.loud_video() {
            video.player.set_volume(gain);
        }
        cx.notify();
    }

    /// The round message playing with sound: its player.
    fn loud_video(&self) -> Option<&Video> {
        let (message, part) = self.media.loud.as_ref()?;
        self.media.videos.get(&format!("{message}/{part}"))
    }

    /// × of the bar (or another conversation took the sound): the voice message stops, the round
    /// one goes back to its small loop, the bar and the status line go.
    pub(crate) fn stop_sound(&mut self, cx: &mut Context<Self>) {
        self.media.voice = None;
        self.media.wanted = None;
        self.media.volume_open = false;
        self.quiet_round(cx);
        now_playing::clear(cx.entity_id(), cx);
        self.media_changed(cx);
    }

    /// The voice and round messages of the feed, top to bottom: what ⏮ ⏭ and the end of one go
    /// through.
    fn sound_parts(&self) -> Vec<(String, usize)> {
        let mut parts = Vec::new();
        for id in &self.order {
            for (index, part) in self.messages[id].parts.iter().enumerate() {
                let sound = match part {
                    MessagePart::Voice(_) => true,
                    MessagePart::Video(spec) => spec.kind == VideoKind::Round,
                    _ => false,
                };
                if sound {
                    parts.push((id.clone(), index));
                }
            }
        }
        parts
    }

    /// ⏮ / ⏭ of the bar: the voice or round message before or after the one that plays.
    fn skip_sound(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(now) = self.now_playing() else {
            return;
        };
        let parts = self.sound_parts();
        if let Some((message, part)) = step_in(&parts, (&now.message, now.part), forward) {
            let (message, part) = (message.clone(), *part);
            self.play_sound_at(&message, part, cx);
        }
    }

    /// At the end of `message`'s `part`: the voice or round message below it plays.
    fn play_next(&mut self, message: &str, part: usize, cx: &mut Context<Self>) {
        let parts = self.sound_parts();
        if let Some((next, index)) = step_in(&parts, (message, part), true) {
            let (next, index) = (next.clone(), *index);
            self.play_sound_at(&next, index, cx);
        }
    }

    /// A voice or round message plays from its start — downloaded, or asked for (it plays when
    /// its message is put again with the file).
    fn play_sound_at(&mut self, message: &str, part: usize, cx: &mut Context<Self>) {
        let Some(found) = self
            .messages
            .get(message)
            .and_then(|found| found.parts.get(part))
            .cloned()
        else {
            return;
        };
        let path = match &found {
            MessagePart::Voice(spec) => spec.path.clone(),
            MessagePart::Video(spec) => spec.path.clone(),
            _ => return,
        };
        match (self.media.allowed(path.as_deref(), cx), found) {
            (Some(path), MessagePart::Voice(_)) => {
                self.start_voice(message, part, &path, None, true, cx)
            }
            (Some(_), _) => self.play_round(message, part, cx),
            (None, _) => {
                self.media.wanted = Some((message.to_string(), part));
                self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
                cx.notify();
            }
        }
    }

    // --- Videos ---

    /// A click on a video part: a video (and a GIF that plays by itself) opens the media viewer;
    /// a round message plays with sound, pauses, goes on; a GIF that doesn't play by itself
    /// starts (or stops); one not downloaded asks the plugin.
    pub(in crate::plugins::ui::conversation::media) fn click_video(
        &mut self,
        message: &str,
        part: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(MessagePart::Video(spec)) = self
            .messages
            .get(message)
            .and_then(|found| found.parts.get(part))
            .cloned()
        else {
            return;
        };
        let key = format!("{message}/{part}");
        self.media.failed.remove(&(message.to_string(), part));
        self.media.broken.remove(&key);
        let path = self.media.allowed(spec.path.as_deref(), cx);
        match spec.kind {
            VideoKind::Video => return self.open_media_viewer(message, part, window, cx),
            VideoKind::Gif if spec.autoplay && path.is_some() => {
                return self.open_media_viewer(message, part, window, cx);
            }
            VideoKind::Gif => {
                match path {
                    Some(_) if !self.media.started.remove(&key) => {
                        self.media.started.insert(key);
                    }
                    Some(_) => {}
                    None => self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx),
                }
                return cx.notify();
            }
            VideoKind::Round => {}
        }
        // A round message.
        if path.is_none() {
            let wanted = (message.to_string(), part);
            self.media.wanted =
                match spec.poster.progress.is_some() && self.media.wanted == Some(wanted.clone()) {
                    true => None,
                    false => Some(wanted),
                };
            self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
            return cx.notify();
        }
        if self.media.is_loud(message, part) {
            if let Some(video) = self.media.videos.get(&key) {
                match video.player.state() {
                    Playback::Playing => {
                        video.player.pause();
                        self.media.loud_paused = true;
                    }
                    _ => {
                        self.media.loud_paused = false;
                        video.player.play().ok();
                    }
                }
            }
            return self.media_changed(cx);
        }
        self.play_round(message, part, cx);
    }

    /// A round message plays with sound from its start, larger; the bar is its.
    fn play_round(&mut self, message: &str, part: usize, cx: &mut Context<Self>) {
        // The voice message stops: one sound at a time, one in the bar.
        self.media.voice = None;
        self.quiet_round(cx);
        self.media.wanted = None;
        let key = format!("{message}/{part}");
        // The muted loop's player goes: the one with sound starts from the beginning.
        if let Some(video) = self.media.videos.remove(&key) {
            video.release(cx);
        }
        self.media.loud = Some((message.to_string(), part));
        self.media.loud_paused = false;
        // Opened here, on the click: the frame after it shows it larger, playing.
        let path = match self
            .messages
            .get(message)
            .and_then(|found| found.parts.get(part))
        {
            Some(MessagePart::Video(spec)) => self.media.allowed(spec.path.as_deref(), cx),
            _ => None,
        };
        if let Some(path) = path {
            self.media.open_video(&key, &path, true, cx);
        }
        now_playing::set(cx.entity().downgrade(), cx);
        let pair = (message.to_string(), part);
        if self.media.played.insert(pair.clone()) {
            self.emit(UiEvent::MediaPlayed((pair.0, pair.1 as u32)), cx);
        }
        cx.notify();
    }

    /// The round message with sound goes back to its small muted loop.
    fn quiet_round(&mut self, cx: &mut Context<Self>) {
        if let Some((message, part)) = self.media.loud.take() {
            if let Some(video) = self.media.videos.remove(&format!("{message}/{part}")) {
                video.release(cx);
            }
            self.media.loud_paused = false;
            cx.notify();
        }
    }

    /// Opens the media viewer on a video or a GIF among the feed's pictures and videos; one not
    /// downloaded opens at once on its poster with a spinner, the plugin downloads it, and the
    /// viewer plays it when it comes ([`Self::media_put`]).
    fn open_media_viewer(
        &mut self,
        message: &str,
        part: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut items = Vec::new();
        let mut clicked = None;
        for id in &self.order {
            for (index, found) in self.messages[id].parts.iter().enumerate() {
                let this = id == message && index == part;
                let item = match found {
                    MessagePart::Image(spec) if !spec.play => {
                        let full = self.allowed_path(spec.full.as_ref(), cx);
                        let path = self.allowed_path(spec.path.as_ref(), cx);
                        match full.or(path) {
                            Some(path) => MediaItem::Picture(ImageSource::File(path)),
                            None => continue,
                        }
                    }
                    MessagePart::Video(spec) if spec.kind != VideoKind::Round => {
                        let path = self.media.allowed(spec.path.as_deref(), cx);
                        if path.is_none() && !this {
                            continue;
                        }
                        MediaItem::Video(VideoItem {
                            path,
                            poster: self
                                .allowed_path(spec.poster.path.as_ref(), cx)
                                .map(ImageSource::File),
                            duration: spec.duration,
                            gif: spec.kind == VideoKind::Gif,
                        })
                    }
                    _ => continue,
                };
                if this {
                    clicked = Some(items.len());
                }
                items.push(item);
            }
        }
        let Some(index) = clicked else {
            return;
        };
        let waiting = matches!(&items[index], MediaItem::Video(video) if video.path.is_none());
        if waiting {
            self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
        }
        // The viewer's video takes the sound.
        if let Some(voice) = &self.media.voice {
            voice.player.pause();
        }
        self.quiet_round(cx);
        let popup = crate::media::image_popup::show_media(items, index, window, cx);
        self.media.viewer = match (waiting, popup) {
            (true, Some(popup)) => {
                popup.update(cx, |popup, cx| popup.set_loading(index, true, cx));
                Some(WaitingViewer {
                    popup: popup.downgrade(),
                    message: message.to_string(),
                    part,
                    index,
                })
            }
            _ => None,
        };
        cx.notify();
    }

    // --- Changes ---

    /// Messages were put: their parts may be played again as new (`media-played`), may play
    /// now — ▶ pressed before the download — and the viewer waiting for a video gets its file.
    pub(in crate::plugins::ui::conversation) fn media_put(
        &mut self,
        ids: &[String],
        cx: &mut Context<Self>,
    ) {
        for id in ids {
            self.media.played.retain(|(message, _)| message != id);
            self.media.failed.retain(|(message, _), _| message != id);
            let prefix = format!("{id}/");
            self.media.broken.retain(|key| !key.starts_with(&prefix));
        }
        if let Some((message, part)) = self.media.wanted.clone()
            && ids.contains(&message)
        {
            match self
                .messages
                .get(&message)
                .and_then(|found| found.parts.get(part))
                .cloned()
            {
                Some(MessagePart::Voice(spec)) => {
                    if let Some(path) = self.media.allowed(spec.path.as_deref(), cx) {
                        self.start_voice(&message, part, &path, None, true, cx);
                    }
                }
                Some(MessagePart::Video(spec)) => {
                    if self.media.allowed(spec.path.as_deref(), cx).is_some() {
                        self.play_round(&message, part, cx);
                    }
                }
                _ => self.media.wanted = None,
            }
        }
        let Some(viewer) = &self.media.viewer else {
            return;
        };
        if !ids.contains(&viewer.message) {
            return;
        }
        let Some(popup) = viewer.popup.upgrade() else {
            self.media.viewer = None;
            return;
        };
        let (message, part, index) = (viewer.message.clone(), viewer.part, viewer.index);
        if let Some(MessagePart::Video(spec)) = self
            .messages
            .get(&message)
            .and_then(|found| found.parts.get(part))
            .cloned()
            && let Some(path) = self.media.allowed(spec.path.as_deref(), cx)
        {
            popup.update(cx, |popup, cx| {
                popup.set_video_path(index, path, cx);
                popup.set_loading(index, false, cx);
            });
            self.media.viewer = None;
        }
    }

    /// A player changed by itself (the end, another sound, the first frame), or the user did
    /// something: the next voice message at the end, the round one back to its loop, the timer
    /// and the status bar's line follow.
    pub(in crate::plugins::ui::conversation::media) fn media_changed(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if let Some(voice) = &self.media.voice
            && voice.player.state() == Playback::Ended
        {
            let (message, part) = (voice.message.clone(), voice.part);
            self.media.voice = None;
            self.play_next(&message, part, cx);
        }
        if let Some((message, part)) = self.media.loud.clone()
            && let Some(video) = self.media.videos.get(&format!("{message}/{part}"))
        {
            let state = video.player.state();
            // At its end, or paused by another sound (not before it started): back to the small
            // loop.
            let taken = state == Playback::Paused
                && !self.media.loud_paused
                && !video.player.position().is_zero();
            if state == Playback::Ended || taken {
                self.quiet_round(cx);
            }
            if state == Playback::Ended {
                self.play_next(&message, part, cx);
            }
        }
        // Nothing left to play with sound (the last one ended, × or another sound): the bar
        // and the status line go.
        if self.media.voice.is_none() && self.media.loud.is_none() {
            self.media.volume_open = false;
            now_playing::clear(cx.entity_id(), cx);
        }
        // A video that failed while playing: its poster and a word on it instead.
        let failed: Vec<(String, String)> = self
            .media
            .videos
            .iter()
            .filter_map(|(key, video)| Some((key.clone(), video.player.error()?)))
            .collect();
        for (key, error) in failed {
            log::warn!("video {key}: {error}");
            if let Some(video) = self.media.videos.remove(&key) {
                video.release(cx);
            }
            if let Some((message, part)) = key.rsplit_once('/')
                && let Ok(part) = part.parse::<usize>()
            {
                self.media
                    .failed
                    .insert((message.to_string(), part), tr("Can't be played").into());
            }
            self.media.broken.insert(key);
        }
        let shown = self.shown;
        self.media.schedule(shown, cx);
        self.media.second = None;
        now_playing::refresh(cx);
        cx.notify();
    }

    /// The frames' timer: new frames of the videos and the animations on screen, the voice
    /// message's place; out of sight (another tab, an inactive or minimized window) the videos
    /// that play on screen stop, the animations freeze on their frames.
    pub(in crate::plugins::ui::conversation::media) fn media_tick(
        &mut self,
        active: bool,
        cx: &mut Context<Self>,
    ) {
        let shown = self.shown;
        let mut changed = false;
        if !(shown && active) {
            self.media.in_sight = false;
        }
        if !(shown && active) && !self.media.videos.is_empty() {
            let loud = self
                .media
                .loud
                .as_ref()
                .map(|(message, part)| format!("{message}/{part}"));
            let quiet: Vec<String> = self
                .media
                .videos
                .keys()
                .filter(|key| Some(*key) != loud.as_ref())
                .cloned()
                .collect();
            for key in quiet {
                if let Some(video) = self.media.videos.remove(&key) {
                    video.release(cx);
                }
            }
            changed = true;
        }
        for video in self.media.videos.values_mut() {
            if let Some(frame) = video.player.frame() {
                video.set_frame(frame, cx);
                changed = true;
            }
        }
        if shown && active {
            let now = Instant::now();
            for playing in self.media.animations.values_mut() {
                changed |= playing.advance(now, cx);
            }
        }
        if let Some(voice) = &self.media.voice
            && voice.player.state() == Playback::Playing
        {
            changed |= shown;
            let second = voice.player.position().as_secs();
            if self.media.second != Some(second) {
                self.media.second = Some(second);
                now_playing::refresh(cx);
            }
        }
        self.media.schedule(shown, cx);
        if changed {
            cx.notify();
        }
    }

    // --- What plays, for the status bar ---

    /// What plays here with sound, or is paused: the round message with sound, else the voice
    /// message.
    pub(crate) fn now_playing(&self) -> Option<NowPlaying> {
        if let Some((message, part)) = &self.media.loud {
            let video = self.loud_video();
            let length = match self.messages.get(message).and_then(|m| m.parts.get(*part)) {
                Some(MessagePart::Video(spec)) => Duration::from_secs(spec.duration.into()),
                _ => Duration::ZERO,
            };
            return Some(NowPlaying {
                message: message.clone(),
                part: *part,
                who: self.who(message),
                round: true,
                position: video.map_or(Duration::ZERO, |video| video.player.position()),
                duration: video
                    .map(|video| video.player.duration())
                    .filter(|duration| !duration.is_zero())
                    .unwrap_or(length),
                // Opening (no player yet) counts as playing: it starts at once.
                playing: video.is_none_or(|video| video.player.state() == Playback::Playing),
            });
        }
        let voice = self.media.voice.as_ref()?;
        Some(NowPlaying {
            message: voice.message.clone(),
            part: voice.part,
            who: voice.who.clone(),
            round: false,
            position: voice.player.position(),
            duration: voice.player.duration(),
            playing: voice.player.state() == Playback::Playing,
        })
    }

    /// ⏸ / ▶ of the bar and of the status bar's line.
    pub(crate) fn toggle_now_playing(&mut self, cx: &mut Context<Self>) {
        if let Some(video) = self.loud_video() {
            match video.player.state() {
                Playback::Playing => {
                    video.player.pause();
                    self.media.loud_paused = true;
                }
                _ => {
                    video.player.play().ok();
                    self.media.loud_paused = false;
                }
            }
            return self.media_changed(cx);
        }
        let Some(voice) = &self.media.voice else {
            return;
        };
        match voice.player.state() {
            Playback::Playing => voice.player.pause(),
            Playback::Paused | Playback::Ended => self.play_voice(cx),
        }
        self.media_changed(cx);
    }

    /// The bar over the feed while a voice message or a round one with sound plays here (or is
    /// paused); none — nothing does.
    pub(crate) fn render_playing_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let now = self.now_playing()?;
        let ui = Theme::ui(cx);
        let fraction =
            (now.position.as_secs_f32() / now.duration.as_secs_f32().max(0.001)).clamp(0., 1.);
        let speed = now_playing::speed(cx);
        let volume = now_playing::volume(cx);
        let parts = self.sound_parts();
        let at = (now.message.as_str(), now.part);
        let (before, after) = (
            step_in(&parts, at, false).is_some(),
            step_in(&parts, at, true).is_some(),
        );
        let skip = |id: &'static str, glyph: IconName, enabled: bool, forward: bool| {
            let tip = if forward {
                tr("Play Next")
            } else {
                tr("Play Previous")
            };
            div()
                .id(id)
                .flex_none()
                .size(px(BAR_BUTTON))
                .rounded(px(crate::base::components::RADIUS_SM))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(glyph, ui.text_muted).size(px(13.)))
                .when(!enabled, |button| button.opacity(0.35))
                .when(enabled, |button| {
                    button
                        .cursor_pointer()
                        .hover(|style| style.bg(ui.hover))
                        .tooltip(crate::base::components::tooltip(tip, None))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.skip_sound(forward, cx)
                        }))
                })
        };
        let toggle = div()
            .id("fg-playing-toggle")
            .flex_none()
            .size(px(BAR_BUTTON))
            .rounded(px(crate::base::components::RADIUS_SM))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|style| style.bg(ui.hover))
            .child(match now.playing {
                true => pause_glyph(12., ui.accent_text).into_any_element(),
                false => play_glyph(26., ui.accent_text),
            })
            .tooltip(crate::base::components::tooltip(
                if now.playing { tr("Pause") } else { tr("Play") },
                None,
            ))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.toggle_now_playing(cx)
            }));
        let kind = match now.round {
            true => tr("video message"),
            false => tr("voice message"),
        };
        let reveal = now.message.clone();
        let title = div()
            .id("fg-playing-title")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(6.))
            .overflow_hidden()
            .whitespace_nowrap()
            .cursor_pointer()
            .child(
                div()
                    .flex_none()
                    .max_w(px(220.))
                    .truncate()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(now.who.clone()),
            )
            // Without a name (no header): the kind is the name already.
            .when(now.who.as_ref() != tr("Voice message"), |title| {
                title
                    .child(div().flex_none().text_color(ui.text_muted).child("·"))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(ui.text_muted)
                            .child(kind),
                    )
            })
            // A click on the text shows the message.
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.reveal(&reveal);
                cx.notify();
            }));
        let anchor = self.media.volume_anchor.clone();
        let volume_button = div()
            .relative()
            .flex_none()
            .child(
                crate::base::components::icon_button(
                    "fg-playing-volume",
                    match volume <= 0. {
                        true => IconName::VolumeOff,
                        false => IconName::Volume,
                    },
                    ui,
                )
                .when(!self.media.volume_open, |button| {
                    button.tooltip(crate::base::components::tooltip(tr("Volume"), None))
                })
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.media.volume_open = !this.media.volume_open;
                    cx.notify();
                })),
            )
            .child(
                canvas(
                    move |bounds, _, _| anchor.set(Some(bounds)),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        let progress = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(BAR_LINE))
            .child(div().h_full().bg(ui.accent).w(relative(fraction)));
        Some(
            div()
                .id("fg-playing")
                .relative()
                .flex_none()
                .h(px(BAR_HEIGHT))
                .pl(px(8.))
                .pr(px(8.))
                .flex()
                .items_center()
                .gap(px(4.))
                .border_b_1()
                .border_color(ui.divider)
                .text_size(px(theme::TEXT_SM))
                .child(skip("fg-playing-back", IconName::SkipBack, before, false))
                .child(toggle)
                .child(skip("fg-playing-next", IconName::SkipForward, after, true))
                .child(div().w(px(6.)))
                .child(title)
                .child(
                    div()
                        .flex_none()
                        .px(px(6.))
                        .whitespace_nowrap()
                        .text_color(ui.text_muted)
                        .child(format!("{} / {}", clock(now.position), clock(now.duration))),
                )
                .child(
                    speed_pill("fg-playing-speed", speed, ui)
                        .tooltip(crate::base::components::tooltip(tr("Speed"), None))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.cycle_speed(cx)
                        })),
                )
                .child(volume_button)
                .child(
                    crate::base::components::icon_button("fg-playing-stop", IconName::Close, ui)
                        .tooltip(crate::base::components::tooltip(tr("Stop"), None))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.stop_sound(cx)
                        })),
                )
                .child(progress)
                .children(self.render_volume(volume, cx))
                .into_any_element(),
        )
    }

    /// The volume's slider under its icon in the bar, while open: a click or a drag along it sets
    /// the volume; a click elsewhere closes it.
    fn render_volume(&self, volume: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.media.volume_open {
            return None;
        }
        let anchor = self.media.volume_anchor.get()?;
        let ui = Theme::ui(cx);
        let track = self.media.volume_track.clone();
        let (down_track, move_track) = (track.clone(), track.clone());
        let (accent, rail, knob_border) = (ui.accent, ui.divider, ui.elevated_border);
        let slider = div()
            .id("fg-volume-slider")
            .w(px(VOLUME_WIDTH))
            .h(px(VOLUME_KNOB + 8.))
            .cursor_pointer()
            .child(
                canvas(
                    move |bounds, _, _| track.set(Some(bounds)),
                    move |bounds, _, window, _| {
                        // The rail inset by half the knob: the knob's middle is the value.
                        let half = px(VOLUME_KNOB / 2.);
                        let left = bounds.origin.x + half;
                        let width = bounds.size.width - half * 2.;
                        let middle = bounds.origin.y + bounds.size.height / 2.;
                        let rail_bounds =
                            Bounds::new(point(left, middle - px(2.)), size(width, px(4.)));
                        window.paint_quad(fill(rail_bounds, rail).corner_radii(px(2.)));
                        let done =
                            Bounds::new(point(left, middle - px(2.)), size(width * volume, px(4.)));
                        window.paint_quad(fill(done, accent).corner_radii(px(2.)));
                        let knob = Bounds::new(
                            point(left + width * volume - half, middle - half),
                            size(half * 2., half * 2.),
                        );
                        window.paint_quad(
                            fill(knob, gpui::white())
                                .corner_radii(half)
                                .border_widths(px(1.))
                                .border_color(knob_border),
                        );
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(at) = knob_at(down_track.get(), event.position.x) {
                        this.set_volume(at, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(MouseButton::Left)
                    && let Some(at) = knob_at(move_track.get(), event.position.x)
                {
                    this.set_volume(at, cx);
                }
            }));
        let panel = crate::base::popup::panel(ui)
            .px(px(10.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                // The icon's own click toggles it.
                if !anchor.contains(&event.position) {
                    this.media.volume_open = false;
                    cx.notify();
                }
            }))
            .child(slider)
            .child(
                div()
                    .w(px(30.))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(format!("{}%", (volume * 100.).round() as u32)),
            );
        Some(
            gpui::deferred(
                gpui::anchored()
                    .anchor(gpui::Corner::TopRight)
                    .position(point(
                        anchor.right(),
                        anchor.bottom() + px(crate::base::popup::POPUP_GAP),
                    ))
                    .snap_to_window_with_margin(px(crate::base::popup::WINDOW_MARGIN))
                    .child(div().occlude().child(panel)),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }
}
