use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{GallerySpec, History};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, EventEmitter, Render, ScrollHandle, SharedString,
    WeakEntity, Window, div, px,
};

use crate::base::components as ui;
use crate::base::theme::Theme;
use crate::media::image_popup::{self, ImagePopup, MediaItem, MediaShown, VideoItem};
use crate::media::image_view::ImageSource;
use crate::plugins::ui::gallery::{GAP, Gallery, GalleryEvent, Grid, INSET, Row, Shows, Viewer};

/// Drawn beyond the screen above and below: scrolling shows no empty rows.
const OVERDRAW: f32 = 400.;

/// The height of a gallery whose window keeps its content's height (a Settings block).
pub const NATURAL_HEIGHT: f32 = 440.;

/// `visible` goes out at most this often while scrolling.
pub(in crate::plugins::ui::gallery) const VISIBLE_EVERY: Duration = Duration::from_millis(200);

impl EventEmitter<GalleryEvent> for Gallery {}

impl Gallery {
    pub fn new(plugin: SharedString, spec: GallerySpec, natural: bool) -> Self {
        Self {
            plugin,
            spec,
            natural,
            scroll: ScrollHandle::new(),
            viewport: Rc::default(),
            visible_sent: None,
            visible_at: None,
            visible_timer: None,
            asked_older: false,
            viewer: None,
        }
    }

    /// The element's spec in the window's new view: its items, whether there are more; whether
    /// the window keeps its content's height.
    pub fn set_spec(&mut self, spec: &GallerySpec, natural: bool, cx: &mut Context<Self>) {
        if self.natural != natural {
            self.natural = natural;
            cx.notify();
        }
        if self.spec == *spec {
            return;
        }
        if self.spec.more != spec.more || self.spec.items.len() != spec.items.len() {
            self.asked_older = false;
        }
        self.spec = spec.clone();
        self.update_viewer(cx);
        cx.notify();
    }

    /// The gallery came again: the viewer's pictures waiting for their full size get it (their
    /// squares' pictures while it is still on the way), a video waiting for its file plays.
    fn update_viewer(&mut self, cx: &mut Context<Self>) {
        let Some(viewer) = &mut self.viewer else {
            return;
        };
        let Some(popup) = viewer.popup.upgrade() else {
            self.viewer = None;
            return;
        };
        let plugin = self.plugin.clone();
        let allowed = |path: Option<&String>, cx: &mut App| {
            let path = PathBuf::from(path?);
            (crate::plugins::images::allowed(&plugin, &path, cx) && path.exists()).then_some(path)
        };
        for (index, (key, shows)) in viewer.items.iter_mut().enumerate() {
            if *shows == Shows::Full {
                continue;
            }
            let Some(item) = self.spec.items.iter().find(|item| item.key == *key) else {
                continue;
            };
            match (*shows, &item.video) {
                (Shows::Poster { .. }, Some(video)) => {
                    if let Some(path) = allowed(video.path.as_ref(), cx) {
                        popup.update(cx, |popup, cx| {
                            popup.set_video_path(index, path, cx);
                            popup.set_loading(index, false, cx);
                        });
                        *shows = Shows::Full;
                    }
                }
                (Shows::Small { path: shown, asked }, None) => {
                    if let Some(full) = allowed(item.image.full.as_ref(), cx) {
                        popup.update(cx, |popup, cx| {
                            popup.replace_picture(index, ImageSource::File(full), cx);
                            popup.set_loading(index, false, cx);
                        });
                        *shows = Shows::Full;
                    } else if !shown && let Some(path) = allowed(item.image.path.as_ref(), cx) {
                        popup.update(cx, |popup, cx| {
                            popup.replace_picture(index, ImageSource::File(path), cx)
                        });
                        *shows = Shows::Small { path: true, asked };
                    }
                }
                _ => {}
            }
        }
    }

    /// An item came into sight in the viewer: one whose full size (a video's file) isn't there
    /// is asked for once, with a spinner over it until it comes.
    fn viewer_shown(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(viewer) = &mut self.viewer else {
            return;
        };
        let Some(popup) = viewer.popup.upgrade() else {
            self.viewer = None;
            return;
        };
        let Some((key, shows)) = viewer.items.get_mut(index) else {
            return;
        };
        match shows {
            Shows::Small { asked, .. } | Shows::Poster { asked } if !*asked => *asked = true,
            _ => return,
        }
        let key = key.clone();
        popup.update(cx, |popup, cx| popup.set_loading(index, true, cx));
        self.emit(UiEvent::Activated(key), cx);
    }

    fn emit(&self, event: UiEvent, cx: &mut Context<Self>) {
        cx.emit(GalleryEvent::Ui(event));
    }

    fn grid(&self) -> Grid {
        let width = self
            .viewport
            .get()
            .map_or(400., |bounds| f32::from(bounds.size.width));
        Grid::new(&self.spec.items, width)
    }

    /// After a frame: the squares on screen go to the plugin (coalesced), the end in sight asks
    /// for more.
    fn observe(&mut self, cx: &mut Context<Self>) {
        let Some(viewport) = self.viewport.get() else {
            return;
        };
        let grid = self.grid();
        let top = -f32::from(self.scroll.offset().y);
        let height = f32::from(viewport.size.height);
        if self.spec.more == History::More && !self.asked_older && top + 2. * height >= grid.height
        {
            self.asked_older = true;
            self.emit(UiEvent::LoadOlder, cx);
        }
        let Some((first, last)) = grid.items_in(top, top + height) else {
            return;
        };
        let pair = (
            self.spec.items[first].key.clone(),
            self.spec.items[last].key.clone(),
        );
        if self.visible_sent.as_ref() == Some(&pair) {
            self.visible_timer = None;
            return;
        }
        let since = self.visible_at.map(|at| at.elapsed());
        if since.is_none_or(|since| since >= VISIBLE_EVERY) {
            self.visible_at = Some(Instant::now());
            self.visible_sent = Some(pair.clone());
            self.visible_timer = None;
            self.emit(UiEvent::Visible(pair), cx);
        } else if self.visible_timer.is_none() {
            let wait = VISIBLE_EVERY - since.unwrap_or_default();
            self.visible_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                this.update(cx, |this, cx| {
                    this.visible_timer = None;
                    this.observe(cx);
                })
                .ok();
            }));
        }
    }

    /// A click on a square: the media viewer at once, with the gallery's pictures and videos
    /// around it — a picture on its full size, else on its square's picture (the clicked one on
    /// its preview, made large and blurred, when it has nothing more) while the plugin downloads
    /// the full size (`activated`); a video on its file, else on its poster while the plugin
    /// downloads it. A `play` picture goes to the plugin.
    fn click(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let allowed = |path: Option<&String>, cx: &mut App| {
            let path = PathBuf::from(path?);
            (crate::plugins::images::allowed(&self.plugin, &path, cx) && path.exists())
                .then_some(path)
        };
        let mut items = Vec::new();
        let mut places = Vec::new();
        let mut shown = None;
        let mut preview = None;
        for (ix, item) in self.spec.items.iter().enumerate() {
            let (media, shows) = match &item.video {
                Some(video) => {
                    let path = allowed(video.path.as_ref(), cx);
                    if path.is_none() && ix != index {
                        continue;
                    }
                    let shows = match path {
                        Some(_) => Shows::Full,
                        None => Shows::Poster { asked: false },
                    };
                    let media = MediaItem::Video(VideoItem {
                        path,
                        poster: allowed(item.image.path.as_ref(), cx).map(ImageSource::File),
                        duration: video.duration,
                        gif: video.kind == flux_plugin::api::ui::VideoKind::Gif,
                    });
                    (media, shows)
                }
                None if item.image.play => continue,
                None => {
                    let full = allowed(item.image.full.as_ref(), cx);
                    let path = allowed(item.image.path.as_ref(), cx);
                    match (full, path, &item.image.preview) {
                        (Some(full), _, _) => {
                            (MediaItem::Picture(ImageSource::File(full)), Shows::Full)
                        }
                        (None, Some(path), _) => (
                            MediaItem::Picture(ImageSource::File(path)),
                            Shows::Small {
                                path: true,
                                asked: false,
                            },
                        ),
                        // Only the preview: the clicked one's is made large and blurred.
                        (None, None, Some(bytes)) if ix == index => {
                            let image = &item.image;
                            preview = Some((bytes.clone(), image.width, image.height));
                            let source = image_popup::conversation_picture(
                                items.len(),
                                "image/jpeg",
                                bytes.as_slice().into(),
                            );
                            (
                                MediaItem::Picture(source),
                                Shows::Small {
                                    path: false,
                                    asked: false,
                                },
                            )
                        }
                        _ => continue,
                    }
                }
            };
            if ix == index {
                shown = Some(items.len());
            }
            items.push(media);
            places.push((item.key.clone(), shows));
        }
        let Some(item) = self.spec.items.get(index) else {
            return;
        };
        let Some(shown) = shown else {
            return self.emit(UiEvent::Activated(item.key.clone()), cx);
        };
        let Some((bytes, width, height)) = preview else {
            return self.open_viewer(items, places, shown, window, cx);
        };
        // Only the preview: made large and blurred off the window's thread, then the viewer opens.
        let blurred = cx.background_executor().spawn(async move {
            crate::plugins::conversation::blurred_preview(&bytes, width, height)
        });
        cx.spawn_in(window, async move |this, cx| {
            let blurred = blurred.await;
            this.update_in(cx, |this, window, cx| {
                if let Some(data) = blurred {
                    items[shown] = MediaItem::Picture(image_popup::conversation_picture(
                        shown,
                        "image/jpeg",
                        data.into(),
                    ));
                }
                this.open_viewer(items, places, shown, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// Opens the media viewer on the `shown`th of `items` (the gallery's items at `places`); the
    /// one in sight asks for its full size when it isn't there.
    fn open_viewer(
        &mut self,
        items: Vec<MediaItem>,
        places: Vec<(String, Shows)>,
        shown: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(popup) = image_popup::show_media(items, shown, window, cx) else {
            // No viewer here: the plugin opens or downloads it as before.
            self.viewer = None;
            if let Some((key, shows)) = places.get(shown)
                && *shows != Shows::Full
            {
                self.emit(UiEvent::Activated(key.clone()), cx);
            }
            return;
        };
        self.viewer = Some(Viewer {
            popup: popup.downgrade(),
            items: places,
            _shown: cx.subscribe(
                &popup,
                |this, _: Entity<ImagePopup>, event: &MediaShown, cx| {
                    this.viewer_shown(event.0, cx)
                },
            ),
        });
        self.viewer_shown(shown, cx);
        // The full size may have come while the preview was made.
        self.update_viewer(cx);
    }

    fn render_square(
        &self,
        index: usize,
        side: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let item = &self.spec.items[index];
        // A video: its length in the corner (the plugin leaves the label to Flux).
        let image = match &item.video {
            Some(video) => {
                let mut image = item.image.clone();
                image.label = Some(match video.kind {
                    flux_plugin::api::ui::VideoKind::Gif => crate::i18n::tr("GIF").to_string(),
                    _ => format!("{}:{:02}", video.duration / 60, video.duration % 60),
                });
                image.play = false;
                image
            }
            None => item.image.clone(),
        };
        let picture = crate::plugins::conversation::render_picture(
            &image,
            (side, side),
            &self.plugin,
            cx.entity_id(),
            window,
            cx,
        );
        div()
            .id(SharedString::from(format!("gallery-{}", item.key)))
            .flex_none()
            .size(px(side))
            .cursor_pointer()
            .child(picture)
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| this.click(index, window, cx)),
            )
            .into_any_element()
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let frame = div()
            .w_full()
            .flex()
            .flex_col()
            .map(|frame| match self.natural {
                true => frame.flex_none().h(px(NATURAL_HEIGHT)),
                false => frame.flex_1().min_h_0(),
            });
        if self.spec.items.is_empty() {
            return frame
                .items_center()
                .justify_center()
                .text_color(ui.text_muted)
                .child(self.spec.empty_text.clone().unwrap_or_default())
                .into_any_element();
        }
        let grid = self.grid();
        let top = -f32::from(self.scroll.offset().y);
        let height = self
            .viewport
            .get()
            .map_or(NATURAL_HEIGHT, |bounds| f32::from(bounds.size.height));
        let rows: Vec<AnyElement> = grid
            .rows_in(top - OVERDRAW, top + height + OVERDRAW)
            .collect::<Vec<_>>()
            .into_iter()
            .map(|ix| {
                let (row, y) = grid.rows[ix].clone();
                let placed = div()
                    .absolute()
                    .top(px(y))
                    .left(px(INSET))
                    .right(px(INSET))
                    .h(px(grid.row_height(&row)));
                match row {
                    Row::Heading(heading) => placed
                        .flex()
                        .items_end()
                        .pb(px(6.))
                        .px(px(2.))
                        .child(ui::section_label(heading, ui).truncate())
                        .into_any_element(),
                    Row::Squares(items) => placed
                        .flex()
                        .gap(px(GAP))
                        .children(
                            items.map(|index| self.render_square(index, grid.side, window, cx)),
                        )
                        .into_any_element(),
                }
            })
            .collect();
        let viewport = self.viewport.clone();
        let weak: WeakEntity<Self> = cx.entity().downgrade();
        frame
            .relative()
            .on_children_prepainted(move |children, _, cx| {
                viewport.set(children.first().copied());
                weak.update(cx, |this, cx| this.observe(cx)).ok();
            })
            .child(
                div()
                    .id("plugin-gallery")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(grid.height + INSET))
                            .children(rows),
                    ),
            )
            .into_any_element()
    }
}
