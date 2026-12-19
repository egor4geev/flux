use std::path::PathBuf;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    ObjectFit, Render, SharedString, Window, div, img, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::motion::{self, Appear};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::media::api::{MediaItem, MediaShown};
use crate::media::image_view::{
    ActualSize, FitToWindow, ImageSource, ImageView, ImageViewEvent, ZoomIn, ZoomOut,
};
use crate::media::ui::image_popup::{
    CONTEXT, Dismiss, ImagePopup, NextPicture, PreviousPicture, TogglePlay, conversation_picture,
    loading_pill, separator,
};
use crate::media::video_view::VideoView;
use crate::workspace::Workspace;

/// The toolbar and the arrows keep this far from the edges (inside the picture's margin).
const EDGE: f32 = 12.;

const TOOLBAR_HEIGHT: f32 = 36.;

const ARROW_SIZE: f32 = 36.;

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
    pub(in crate::media::ui::image_popup) fn new(
        pictures: Vec<ImageSource>,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        let index = index.min(pictures.len().saturating_sub(1));
        let mut popup = Self {
            focus_handle: cx.focus_handle(),
            views: vec![None; pictures.len()],
            loading: vec![false; pictures.len()],
            videos: vec![None; pictures.len()],
            player: None,
            pictures,
            index,
            _subscriptions: Vec::new(),
        };
        popup.show(index, cx);
        popup
    }

    /// The media viewer: pictures and videos.
    pub(in crate::media::ui::image_popup) fn with_media(
        items: Vec<MediaItem>,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Self {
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
            player: None,
            pictures,
            index,
            _subscriptions: Vec::new(),
        };
        popup.show(index, cx);
        popup
    }

    /// Its pictures' views and the video playing (the memory report).
    pub(crate) fn count_images(
        &self,
        pictures: &mut crate::media::image_memory::Tally,
        videos: &mut crate::media::image_memory::Tally,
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
    fn item_path(&self) -> Option<PathBuf> {
        match self.videos.get(self.index) {
            Some(Some(video)) => video.path.clone(),
            _ => match self.pictures.get(self.index)? {
                ImageSource::File(path) => Some(path.clone()),
                ImageSource::Bytes { .. } => None,
            },
        }
    }

    /// A video without a local file only has a poster, which must not be saved as the video.
    fn save_source(&self) -> Option<ImageSource> {
        if let Some(Some(video)) = self.videos.get(self.index) {
            return video.path.clone().map(ImageSource::File);
        }
        self.pictures
            .get(self.index)
            .filter(|source| !matches!(source, ImageSource::Bytes { data, .. } if data.is_empty()))
            .cloned()
    }

    fn file_buttons(&self, ui: UiColors, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let Some(source) = self.save_source() else {
            return Vec::new();
        };
        let has_file = matches!(source, ImageSource::File(_));
        let reveal = if cfg!(target_os = "windows") {
            tr("Show in Explorer")
        } else {
            tr("Show in Finder")
        };
        let mut buttons = vec![
            separator(ui).into_any_element(),
            ui::icon_button("image-popup-save", IconName::Download, ui)
                .tooltip(ui::tooltip(tr("Save As…"), None))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    if let Some(source) = this.save_source() {
                        source.save_as(window, cx);
                    }
                }))
                .into_any_element(),
        ];
        if has_file {
            buttons.push(
                ui::icon_button("image-popup-reveal", IconName::FolderOpen, ui)
                    .tooltip(ui::tooltip(reveal, None))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        if let Some(path) = this.item_path() {
                            crate::plugins::conversation::reveal_path(&path, cx);
                        }
                    }))
                    .into_any_element(),
            );
            buttons.push(
                ui::icon_button("image-popup-open", IconName::LayoutEditor, ui)
                    .tooltip(ui::tooltip(tr("Open"), None))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        if let Some(path) = this.item_path() {
                            crate::plugins::conversation::open_with_system(&path, cx);
                        }
                    }))
                    .into_any_element(),
            );
        }
        buttons
    }

    /// The toolbar over a video: the counter, its name and length, the file's buttons and ×.
    fn render_video_toolbar(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let video = self.videos.get(self.index).cloned().flatten();
        let name: SharedString = video
            .as_ref()
            .and_then(|video| video.path.as_ref())
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr("Video").to_string())
            .into();
        let length = video.as_ref().map_or(0, |video| video.duration);
        let details = format!("{}:{:02}", length / 60, length % 60);
        let counter = (self.pictures.len() > 1)
            .then(|| format!("{} / {}", self.index + 1, self.pictures.len()));
        let toolbar = crate::base::popup::panel(ui)
            .id("image-popup-toolbar")
            .occlude()
            .min_w_0()
            .h(px(TOOLBAR_HEIGHT))
            .pl(px(12.))
            .pr(px(5.))
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(theme::TEXT_SM))
            .children(counter.map(|counter| {
                div()
                    .flex_none()
                    .mr_1()
                    .whitespace_nowrap()
                    .text_color(ui.text_muted)
                    .child(counter)
            }))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.foreground)
                    .child(name),
            )
            .child(
                div()
                    .min_w_0()
                    .ml_1()
                    .truncate()
                    .text_color(ui.dim)
                    .child(details),
            )
            .children(self.file_buttons(ui, cx))
            .child(separator(ui))
            .child(
                ui::icon_button("image-popup-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), ui::shortcut_for(&Dismiss, cx)))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            );
        div()
            .absolute()
            .top(px(EDGE))
            .left(px(EDGE))
            .right(px(EDGE))
            .flex()
            .justify_center()
            .child(toolbar)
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
                    ImageSource::File(path) => crate::plugins::images::file(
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
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(EDGE))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("image-popup-strip")
                    .occlude()
                    .flex()
                    .gap(px(6.))
                    .p(px(4.))
                    .rounded(px(ui::RADIUS_MD))
                    .children(thumbs),
            )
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
        self._subscriptions.extend([
            cx.observe(&view, |_, _, cx| cx.notify()),
            cx.subscribe(&view, |_, _, event: &ImageViewEvent, cx| {
                if *event == ImageViewEvent::Dismiss {
                    cx.emit(DismissEvent);
                }
            }),
        ]);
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
    fn neighbor(&self, step: isize) -> Option<usize> {
        self.index
            .checked_add_signed(step)
            .filter(|index| *index < self.pictures.len())
    }

    fn go(&mut self, step: isize, cx: &mut Context<Self>) {
        if let Some(index) = self.neighbor(step) {
            self.show(index, cx);
        }
    }

    /// The picture in sight in an image tab (what a thumbnail's click did before the popup).
    fn open_in_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.pictures.get(self.index).cloned() else {
            return;
        };
        let Some(workspace) = window.root::<Workspace>().flatten() else {
            return;
        };
        workspace.update(cx, |workspace, cx| {
            workspace.dismiss_modal(window, cx);
            workspace.open_image(source, true, window, cx);
        });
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

    /// The toolbar at the top: the counter, the name and the size, the zoom, Open in Tab and ×.
    fn render_toolbar(
        &self,
        view: &Entity<ImageView>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let image = view.read(cx);
        let name = image.title();
        let details = image.details();
        let zoom = image.zoom_controls(view, image.target_scale(), ui, cx);
        let counter = (self.pictures.len() > 1)
            .then(|| format!("{} / {}", self.index + 1, self.pictures.len()));
        let toolbar = crate::base::popup::panel(ui)
            .id("image-popup-toolbar")
            .occlude()
            .min_w_0()
            .h(px(TOOLBAR_HEIGHT))
            .pl(px(12.))
            .pr(px(5.))
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(theme::TEXT_SM))
            .children(counter.map(|counter| {
                div()
                    .flex_none()
                    .mr_1()
                    .whitespace_nowrap()
                    .text_color(ui.text_muted)
                    .child(counter)
            }))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.foreground)
                    .child(name),
            )
            .child(
                div()
                    .min_w_0()
                    .ml_1()
                    .truncate()
                    .text_color(ui.dim)
                    .child(details),
            )
            .child(separator(ui))
            .children(zoom)
            .child(separator(ui))
            .child(
                ui::text_button("image-popup-open-in-tab", tr("Open in Tab"), false, ui)
                    .on_click(cx.listener(|this, _, window, cx| this.open_in_tab(window, cx))),
            )
            .children(self.file_buttons(ui, cx))
            .child(
                ui::icon_button("image-popup-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), ui::shortcut_for(&Dismiss, cx)))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            );
        // The row spans the window but takes no clicks: beside the toolbar, a click still closes.
        div()
            .absolute()
            .top(px(EDGE))
            .left(px(EDGE))
            .right(px(EDGE))
            .flex()
            .justify_center()
            .child(toolbar)
    }

    /// The arrow at a side: the previous picture (`step` −1, on the left) or the next one; at the
    /// end of the pictures it is dimmed.
    fn render_arrow(
        &self,
        step: isize,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let available = self.neighbor(step).is_some();
        let (id, label, keys) = if step < 0 {
            (
                "image-popup-previous",
                tr("Previous Picture"),
                ui::shortcut_for(&PreviousPicture, cx),
            )
        } else {
            (
                "image-popup-next",
                tr("Next Picture"),
                ui::shortcut_for(&NextPicture, cx),
            )
        };
        let chevron = icon(IconName::ChevronRight, ui.foreground).size(px(16.));
        let chevron = if step < 0 {
            chevron.with_transformation(gpui::Transformation::rotate(gpui::radians(
                std::f32::consts::PI,
            )))
        } else {
            chevron
        };
        // The surface stays opaque under the mouse: the veil is behind it.
        let hover = motion::mix(ui.elevated, UiColors::tint(ui.hover, 1.), ui.hover.a);
        let button = div()
            .id(id)
            .occlude()
            .size(px(ARROW_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .active(motion::press)
            .tooltip(ui::tooltip(label, keys))
            .child(chevron)
            .when(available, |button| {
                button.on_click(cx.listener(move |this, _, _, cx| this.go(step, cx)))
            });
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .when(step < 0, |side| side.left(px(EDGE)))
            .when(step > 0, |side| side.right(px(EDGE)))
            .flex()
            .items_center()
            .child(ui::available(button, available))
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
        let video = self.videos.get(self.index).is_some_and(Option::is_some);
        let media = self.videos.iter().any(Option::is_some);
        let several = self.pictures.len() > 1;
        div()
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
            .relative()
            .size_full()
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            // Another picture fades in in its place.
            .children(view.clone().map(|view| {
                Appear::fade().apply(
                    ("image-popup-picture", self.index),
                    div().absolute().size_full().child(view),
                )
            }))
            // A video plays in a box of the window's middle, as a picture fits it.
            .children(player.map(|player| {
                div()
                    .absolute()
                    .inset_0()
                    .px(px(EDGE + ARROW_SIZE + 16.))
                    .pt(px(EDGE + TOOLBAR_HEIGHT + 16.))
                    .pb(px(EDGE + THUMB_HEIGHT + 24.))
                    .child(
                        div()
                            .size_full()
                            .rounded(px(ui::RADIUS_MD))
                            .overflow_hidden()
                            .bg(gpui::black())
                            .child(player),
                    )
            }))
            .when(self.loading.get(self.index) == Some(&true), |popup| {
                popup.child(loading_pill(self.index))
            })
            .children(
                view.filter(|_| !video)
                    .map(|view| self.render_toolbar(&view, ui, cx)),
            )
            .when(video, |popup| {
                popup.child(self.render_video_toolbar(ui, cx))
            })
            .when(media && several, |popup| {
                popup.child(self.render_strip(window, cx))
            })
            .when(several, |popup| {
                popup
                    .child(self.render_arrow(-1, ui, cx))
                    .child(self.render_arrow(1, ui, cx))
            })
    }
}
