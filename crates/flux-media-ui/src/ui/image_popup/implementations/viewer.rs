use std::path::PathBuf;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    ObjectFit, Render, Window, div, img, px,
};

use crate::api::{MediaAbout, MediaItem, MediaShown};
use crate::image_view::{ActualSize, FitToWindow, ImageSource, ImageView, ZoomIn, ZoomOut};
use crate::ui::image_popup::{
    CONTEXT, Dismiss, ImagePopup, NextPicture, PreviousPicture, TogglePlay, conversation_picture,
    loading_pill, open_in_tab,
};
use crate::video_view::VideoView;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::motion::Appear;
use flux_base::theme::{Theme, UiColors};

/// The window's largest size, and what it leaves of Flux's window around it.
const WIDTH: f32 = 1080.;
const HEIGHT: f32 = 720.;
const AROUND: f32 = 28.;

/// The strip of thumbnails at the bottom.
const THUMB_WIDTH: f32 = 56.;

const THUMB_HEIGHT: f32 = 40.;

impl EventEmitter<DismissEvent> for ImagePopup {}

impl EventEmitter<MediaShown> for ImagePopup {}

impl Focusable for ImagePopup {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ImagePopup {
    pub fn new(pictures: Vec<ImageSource>, index: usize, cx: &mut Context<Self>) -> Self {
        let index = index.min(pictures.len().saturating_sub(1));
        let mut popup = Self {
            focus_handle: cx.focus_handle(),
            views: vec![None; pictures.len()],
            loading: vec![false; pictures.len()],
            videos: vec![None; pictures.len()],
            about: Vec::new(),
            player: None,
            pictures,
            index,
            _subscriptions: Vec::new(),
        };
        popup.show(index, cx);
        popup
    }

    /// The media viewer: pictures and videos.
    pub fn with_media(items: Vec<MediaItem>, index: usize, cx: &mut Context<Self>) -> Self {
        let (pictures, videos) = items
            .into_iter()
            .enumerate()
            .map(|(at, item)| match item {
                MediaItem::Picture(source) => (source, None),
                MediaItem::Video(video) => (
                    video.poster.clone().unwrap_or_else(|| {
                        conversation_picture(at, "image/png", Arc::from(&[][..]))
                    }),
                    Some(video),
                ),
            })
            .unzip::<_, _, Vec<_>, Vec<_>>();
        let index = index.min(pictures.len().saturating_sub(1));
        let mut popup = Self {
            focus_handle: cx.focus_handle(),
            views: vec![None; pictures.len()],
            loading: vec![false; pictures.len()],
            videos,
            about: Vec::new(),
            player: None,
            pictures,
            index,
            _subscriptions: Vec::new(),
        };
        popup.show(index, cx);
        popup
    }

    /// Who showed each item, when and with what words: the line under the item in sight.
    pub fn set_about(&mut self, about: Vec<MediaAbout>, cx: &mut Context<Self>) {
        self.about = about;
        cx.notify();
    }

    /// Its pictures' views and the video playing (the memory report).
    pub fn count_images(
        &self,
        pictures: &mut crate::image_memory::Tally,
        videos: &mut crate::image_memory::Tally,
        cx: &App,
    ) {
        for view in self.views.iter().flatten() {
            view.read(cx).count_images(pictures);
        }
        if let Some((_, player)) = &self.player {
            player.read(cx).count_images(videos);
        }
    }

    /// The `index`th video's file came: it plays if it is in sight.
    pub fn set_video_path(&mut self, index: usize, path: PathBuf, cx: &mut Context<Self>) {
        if let Some(Some(video)) = self.videos.get_mut(index) {
            video.path = Some(path);
            cx.notify();
        }
    }

    /// The player of the video in sight, made when it comes into sight; another one's goes.
    fn player(&mut self, cx: &mut Context<Self>) -> Option<Entity<VideoView>> {
        let video = self.videos.get(self.index).cloned().flatten();
        let Some((path, gif)) = video.and_then(|video| Some((video.path?, video.gif))) else {
            self.player = None;
            return None;
        };
        if let Some((at, player)) = &self.player
            && *at == self.index
        {
            return Some(player.clone());
        }
        let player = cx.new(|cx| VideoView::new(path, gif, cx));
        self._subscriptions
            .push(cx.observe(&player, |_, _, cx| cx.notify()));
        self.player = Some((self.index, player.clone()));
        Some(player)
    }

    /// The file of the item in sight: a picture's, a video's.
    pub(in crate::ui::image_popup) fn item_path(&self) -> Option<PathBuf> {
        match self.videos.get(self.index) {
            Some(Some(video)) => video.path.clone(),
            _ => match self.pictures.get(self.index)? {
                ImageSource::File(path) => Some(path.clone()),
                ImageSource::Bytes { .. } => None,
            },
        }
    }

    /// A video without a local file only has a poster, which must not be saved as the video.
    pub(in crate::ui::image_popup) fn save_source(&self) -> Option<ImageSource> {
        if let Some(Some(video)) = self.videos.get(self.index) {
            return video.path.clone().map(ImageSource::File);
        }
        self.pictures
            .get(self.index)
            .filter(|source| !matches!(source, ImageSource::Bytes { data, .. } if data.is_empty()))
            .cloned()
    }

    /// The strip of thumbnails at the bottom (the media viewer): a click goes to one.
    fn render_strip(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let scale = window.scale_factor();
        let device = |side: f32| (side * scale).ceil() as u32;
        let view = cx.entity_id();
        let first = self.index.saturating_sub(6);
        let last = (self.index + 7).min(self.pictures.len());
        let thumbs: Vec<gpui::AnyElement> = (first..last)
            .map(|at| {
                let picture = match &self.pictures[at] {
                    ImageSource::File(path) => crate::pictures::file(
                        path,
                        device(THUMB_WIDTH),
                        device(THUMB_HEIGHT),
                        view,
                        cx,
                    ),
                    ImageSource::Bytes { .. } => None,
                };
                let video = self.videos.get(at).cloned().flatten();
                let label = video.map(|video| match video.gif {
                    true => tr("GIF").to_string(),
                    false => format!("{}:{:02}", video.duration / 60, video.duration % 60),
                });
                let current = at == self.index;
                div()
                    .id(("image-popup-thumb", at))
                    .relative()
                    .flex_none()
                    .w(px(THUMB_WIDTH))
                    .h(px(THUMB_HEIGHT))
                    .rounded(px(ui::RADIUS_SM))
                    .overflow_hidden()
                    .bg(UiColors::tint(ui.foreground, 0.08))
                    .border_2()
                    .border_color(if current {
                        ui.accent
                    } else {
                        gpui::transparent_black()
                    })
                    .opacity(if current { 1. } else { 0.7 })
                    .cursor_pointer()
                    .hover(|style| style.opacity(1.))
                    .children(
                        picture.map(|image| img(image).size_full().object_fit(ObjectFit::Cover)),
                    )
                    .children(label.map(|label| {
                        div()
                            .absolute()
                            .right(px(2.))
                            .bottom(px(2.))
                            .px(px(3.))
                            .rounded(px(3.))
                            .bg(gpui::black().opacity(0.55))
                            .text_size(px(9.))
                            .text_color(gpui::white())
                            .child(label)
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.show(at, cx)))
                    .into_any_element()
            })
            .collect();
        div()
            .id("image-popup-strip")
            .flex_none()
            .flex()
            .justify_center()
            .gap(px(6.))
            .p(px(8.))
            .border_t_1()
            .border_color(ui.divider)
            .children(thumbs)
    }

    /// Brings the `index`th picture into sight; its neighbors start loading, so ← / → show them
    /// at once.
    fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        self.index = index;
        for index in index.saturating_sub(1)..=index + 1 {
            self.view(index, cx);
        }
        cx.emit(MediaShown(index));
        cx.notify();
    }

    /// The view of the `index`th picture, made the first time it is asked for.
    fn view(&mut self, index: usize, cx: &mut Context<Self>) -> Option<Entity<ImageView>> {
        if let Some(Some(video)) = self.videos.get(index)
            && video.poster.is_none()
        {
            return None;
        }
        let source = self.pictures.get(index)?.clone();
        if let Some(view) = &self.views[index] {
            return Some(view.clone());
        }
        let view = cx.new(|cx| ImageView::popup(source, cx));
        self._subscriptions
            .push(cx.observe(&view, |_, _, cx| cx.notify()));
        self.views[index] = Some(view.clone());
        Some(view)
    }

    /// The `index`th picture's full size is on the way (a spinner over it), or came.
    pub fn set_loading(&mut self, index: usize, loading: bool, cx: &mut Context<Self>) {
        if let Some(slot) = self.loading.get_mut(index) {
            *slot = loading;
            cx.notify();
        }
    }

    /// The `index`th picture is now `source`: its full size came (a plugin's conversation).
    pub fn replace_picture(&mut self, index: usize, source: ImageSource, cx: &mut Context<Self>) {
        if index >= self.pictures.len() || self.pictures[index] == source {
            return;
        }
        self.pictures[index] = source;
        self.views[index] = None;
        if index.abs_diff(self.index) <= 1 {
            self.view(index, cx);
        }
        cx.notify();
    }

    /// The picture `step` away from the one in sight, if there is one.
    pub(in crate::ui::image_popup) fn neighbor(&self, step: isize) -> Option<usize> {
        self.index
            .checked_add_signed(step)
            .filter(|index| *index < self.pictures.len())
    }

    pub(in crate::ui::image_popup) fn go(&mut self, step: isize, cx: &mut Context<Self>) {
        if let Some(index) = self.neighbor(step) {
            self.show(index, cx);
        }
    }

    /// The picture in sight in an image tab (what a thumbnail's click did before the popup).
    pub(in crate::ui::image_popup) fn open_in_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(source) = self.pictures.get(self.index).cloned() else {
            return;
        };
        open_in_tab(source, window, cx);
    }

    /// The view in sight takes a zoom key.
    fn zoom(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut ImageView, &mut Window, &mut Context<ImageView>),
    ) {
        if let Some(view) = self.view(self.index, cx) {
            view.update(cx, |view, cx| act(view, window, cx));
        }
    }
}

impl Render for ImagePopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let player = self.player(cx);
        let view = match player {
            Some(_) => None,
            None => self.view(self.index, cx),
        };
        let media = self.videos.iter().any(Option::is_some);
        let several = self.pictures.len() > 1;
        // A video's poster is not a picture of its own: no zoom, no tab for it.
        let video = self.videos.get(self.index).is_some_and(Option::is_some);
        let picture = view.as_ref().filter(|_| !video);
        let head = self.render_head(picture, ui, cx);
        let foot = self.render_foot(picture, ui, cx);
        let viewport = window.viewport_size();
        ui::window(ui)
            .id("image-popup")
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &PreviousPicture, _, cx| this.go(-1, cx)))
            .on_action(cx.listener(|this, _: &NextPicture, _, cx| this.go(1, cx)))
            .on_action(cx.listener(|this, _: &TogglePlay, _, cx| {
                if let Some((_, player)) = &this.player {
                    player.update(cx, |player, cx| player.toggle(cx));
                }
            }))
            .on_action(cx.listener(|this, action: &ZoomIn, window, cx| {
                this.zoom(window, cx, |view, window, cx| {
                    view.zoom_in(action, window, cx)
                })
            }))
            .on_action(cx.listener(|this, action: &ZoomOut, window, cx| {
                this.zoom(window, cx, |view, window, cx| {
                    view.zoom_out(action, window, cx)
                })
            }))
            .on_action(cx.listener(|this, action: &ActualSize, window, cx| {
                this.zoom(window, cx, |view, window, cx| {
                    view.actual_size(action, window, cx)
                })
            }))
            .on_action(cx.listener(|this, action: &FitToWindow, window, cx| {
                this.zoom(window, cx, |view, window, cx| {
                    view.fit_to_window(action, window, cx)
                })
            }))
            .w(side(viewport.width, WIDTH))
            .h(side(viewport.height, HEIGHT))
            .child(head)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .bg(ui.editor)
                    // Another picture fades in in its place.
                    .children(view.map(|view| {
                        Appear::fade().apply(
                            ("image-popup-picture", self.index),
                            div().absolute().size_full().child(view),
                        )
                    }))
                    .children(player.map(|player| div().absolute().size_full().child(player)))
                    .when(self.loading.get(self.index) == Some(&true), |body| {
                        body.child(loading_pill(self.index))
                    }),
            )
            .when(media && several, |popup| {
                popup.child(self.render_strip(window, cx))
            })
            .child(foot)
    }
}

/// A side of the popup's window in Flux's window, which is `room` large there.
fn side(room: gpui::Pixels, most: f32) -> gpui::Pixels {
    (room - px(2. * AROUND)).min(px(most)).max(px(0.))
}
