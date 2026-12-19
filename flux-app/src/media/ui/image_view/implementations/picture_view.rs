use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, PinchEvent, Pixels, Point,
    RenderImage, ScrollHandle, ScrollWheelEvent, SharedString, Size, Window, canvas, div, img,
    point, px, size,
};

use crate::base::icons::IconName;
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, motion};
use crate::i18n::{tr, trf};
use crate::media::api::ImageViewEvent;
use crate::media::ui::image_view::{
    ActualSize, CONTEXT, Decoded, FitToWindow, HandZoom, ImageSource, ImageView, Load, Loaded,
    MAX_RASTER, MAX_ZOOM, MIN_ZOOM, Pan, Picture, Place, ShowText, Span, Zoom, ZoomGlide, ZoomIn,
    ZoomOut, checkerboard, draw_svg, format_size, is_svg, message, pinch_zoom, read, svg_switch,
    wheel_zoom, zoom_step,
};

/// Room around the picture inside the tab.
pub(in crate::media::ui::image_view) const PADDING: f32 = 16.;

/// Room around the picture in the popup: the popup's toolbar and arrows sit in it.
const POPUP_MARGIN: f32 = 64.;

/// The rounding of the picture in the popup.
const POPUP_RADIUS: f32 = ui::RADIUS_MD;

/// How often a view holding a picture looks whether it is still drawn.
const WATCH_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// How long a picture out of sight stays decoded: switching tabs back and forth doesn't read it
/// again, a tab left behind lets it go.
const HIDDEN_RELEASE: std::time::Duration = std::time::Duration::from_secs(30);

impl EventEmitter<ImageViewEvent> for ImageView {}

impl ImageView {
    pub fn new(source: ImageSource, cx: &mut Context<Self>) -> Self {
        Self::at(source, Place::Tab, cx)
    }

    /// A picture of the popup ([`Place::Popup`]).
    pub fn popup(source: ImageSource, cx: &mut Context<Self>) -> Self {
        Self::at(source, Place::Popup, cx)
    }

    fn at(source: ImageSource, place: Place, cx: &mut Context<Self>) -> Self {
        let title = source.name();
        let release = cx.on_release(|view: &mut Self, cx| view.release_images(cx));
        let mut view = Self {
            source,
            place,
            title: title.into(),
            focus_handle: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            load: Load::Loading,
            zoom: Zoom::Fit,
            viewport: Rc::new(Cell::new(Size::default())),
            pan: None,
            bytes: 0,
            format: "",
            modified: None,
            text: None,
            appeared: None,
            previous: None,
            glide: None,
            hand: None,
            display: (0, 0),
            _watch: None,
            _loading: None,
            _release: release,
        };
        view.load = Load::Idle;
        view
    }

    /// Drops every decoded GPU atlas image held by this view so closed tabs/popups free VRAM.
    fn release_images(&mut self, cx: &mut App) {
        if let Some(prev) = self.previous.take() {
            cx.drop_image(prev, None);
        }
        match std::mem::replace(&mut self.load, Load::Loading) {
            Load::Ready(Picture::Raster { image, full, .. }) => {
                cx.drop_image(image, None);
                if let Some(full) = full {
                    cx.drop_image(full, None);
                }
            }
            Load::Ready(Picture::Svg {
                raster: Some((_, image)),
                ..
            }) => cx.drop_image(image, None),
            _ => {}
        }
    }

    pub fn source(&self) -> &ImageSource {
        &self.source
    }

    /// The picture drawn and the one a reload replaced, fading out (the memory report).
    pub(crate) fn count_images(&self, tally: &mut crate::media::image_memory::Tally) {
        if let Some(image) = self.current_image() {
            tally.image(&image);
        }
        if let Load::Ready(Picture::Raster { image, .. }) = &self.load {
            tally.image(image);
        }
        if let Some(previous) = &self.previous {
            tally.image(previous);
        }
    }

    pub fn path(&self) -> Option<&Path> {
        match &self.source {
            ImageSource::File(path) => Some(path),
            ImageSource::Bytes { .. } => None,
        }
    }

    pub fn title(&self) -> SharedString {
        self.title.clone()
    }

    /// The file was renamed or moved: the tab follows it.
    pub fn set_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if let Some(name) = path.file_name() {
            self.title = name.to_string_lossy().into_owned().into();
        }
        self.source = ImageSource::File(path);
        cx.notify();
    }

    /// The file may have changed on disk: read again when it was written since.
    pub fn reload_if_changed(&mut self, cx: &mut Context<Self>) {
        let ImageSource::File(path) = &self.source else {
            return;
        };
        if self.text.is_some() || matches!(self.load, Load::Idle) {
            return;
        }
        let path = path.clone();
        let known = self.modified;
        cx.spawn(async move |this, cx| {
            let modified = cx
                .background_spawn(
                    async move { std::fs::metadata(&path).and_then(|m| m.modified()) },
                )
                .await
                .ok();
            if modified.is_some() && modified != known {
                this.update(cx, |this, cx| this.load(cx)).ok();
            }
        })
        .detach();
    }

    /// An SVG's text from its editor (unsaved edits): the preview shows it; `None` — the file.
    pub fn set_text(&mut self, text: Option<String>, cx: &mut Context<Self>) {
        if self.text == text {
            return;
        }
        let back_to_file = text.is_none() && self.text.is_some();
        self.text = text;
        if (self.text.is_some() || back_to_file) && !matches!(self.load, Load::Idle) {
            self.load(cx);
        }
    }

    /// Reads and decodes the picture in the background; what was shown stays until it is ready.
    fn load(&mut self, cx: &mut Context<Self>) {
        let source = self.source.clone();
        let text = self.text.clone();
        let display = self.display;
        let read = cx.background_spawn(async move { read(&source, text, Some(display)) });
        self._loading = Some(cx.spawn(async move |this, cx| {
            let loaded = read.await;
            this.update(cx, |this, cx| this.loaded(loaded, cx)).ok();
        }));
    }

    fn loaded(&mut self, loaded: Loaded, cx: &mut Context<Self>) {
        self.bytes = loaded.bytes;
        self.format = loaded.format;
        if loaded.modified.is_some() {
            self.modified = loaded.modified;
        }
        // Typing in an SVG's text redraws it at once: the path of input doesn't animate.
        if let Some(old_prev) = self.previous.take() {
            cx.drop_image(old_prev, None);
        }
        let previous = self.current_image();
        let fade = self.text.is_none() && loaded.picture.is_ok() && motion::enabled();
        self.appeared = fade.then(Instant::now);
        if fade {
            self.previous = previous;
        } else if let Some(old) = previous {
            cx.drop_image(old, None);
        }
        self.load = match loaded.picture {
            Ok(Decoded::Raster(image, width, height)) => Load::Ready(Picture::Raster {
                image,
                width,
                height,
                full: None,
                loading_full: None,
            }),
            Ok(Decoded::Svg(tree)) => Load::Ready(Picture::Svg {
                tree,
                raster: None,
                drawing: None,
            }),
            Err(error) => Load::Failed(error),
        };
        self.watch(cx);
        cx.notify();
    }

    /// While the view holds a picture, looks every [`WATCH_EVERY`] whether a window still draws
    /// it: out of sight, the full-size picture goes at once, the rest after [`HIDDEN_RELEASE`]
    /// (the tab reads it again when shown).
    fn watch(&mut self, cx: &mut Context<Self>) {
        if self._watch.is_some() {
            return;
        }
        let view = cx.entity_id();
        self._watch = Some(cx.spawn(async move |this, cx| {
            let mut hidden_since: Option<Instant> = None;
            loop {
                cx.background_executor().timer(WATCH_EVERY).await;
                let go_on = this.update(cx, |this, cx| {
                    if cx.entity_drawn(view) {
                        hidden_since = None;
                        return true;
                    }
                    let since = *hidden_since.get_or_insert_with(Instant::now);
                    this.drop_full(cx);
                    if since.elapsed() >= HIDDEN_RELEASE && this.pan.is_none() {
                        this.release_images(cx);
                        this.load = Load::Idle;
                        this.glide = None;
                        this._loading = None;
                        this._watch = None;
                        return false;
                    }
                    true
                });
                if !matches!(go_on, Ok(true)) {
                    break;
                }
            }
        }));
    }

    /// Lets the full-size picture go (zoomed out, out of sight): the screen's one shows.
    fn drop_full(&mut self, cx: &mut App) {
        if let Load::Ready(Picture::Raster {
            full, loading_full, ..
        }) = &mut self.load
        {
            *loading_full = None;
            if let Some(full) = full.take() {
                cx.drop_image(full, None);
            }
        }
    }

    /// The raster picture to draw at `device` pixels for its width: the screen's one, or — when
    /// that is smaller than shown — the full-size one, decoded in the background as asked for.
    fn raster_image(&mut self, device: f32, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let Load::Ready(Picture::Raster {
            image,
            width,
            full,
            loading_full,
            ..
        }) = &mut self.load
        else {
            return None;
        };
        let held = image.size(0).width.0.max(1) as f32;
        let wanted = held < *width as f32 && device > held * 1.02;
        if !wanted {
            if full.is_some() || loading_full.is_some() {
                self.drop_full(cx);
            }
            return self.current_image();
        }
        if full.is_none() && loading_full.is_none() {
            let source = self.source.clone();
            let text = self.text.clone();
            *loading_full = Some(cx.spawn(async move |this, cx| {
                let loaded = cx
                    .background_spawn(async move { read(&source, text, None) })
                    .await;
                this.update(cx, |this, cx| {
                    if let Load::Ready(Picture::Raster {
                        full, loading_full, ..
                    }) = &mut this.load
                        && loading_full.take().is_some()
                        && let Ok(Decoded::Raster(image, ..)) = loaded.picture
                    {
                        *full = Some(image);
                    }
                    cx.notify();
                })
                .ok();
            }));
        }
        self.current_image()
    }

    /// The picture drawn now: a raster one (at full size when held), or an SVG's drawing.
    fn current_image(&self) -> Option<Arc<RenderImage>> {
        match &self.load {
            Load::Ready(Picture::Raster { image, full, .. }) => {
                Some(full.as_ref().unwrap_or(image).clone())
            }
            Load::Ready(Picture::Svg { raster, .. }) => {
                raster.as_ref().map(|(_, image)| image.clone())
            }
            _ => None,
        }
    }

    /// The picture's own size: pixels, or the SVG's units.
    fn natural_size(&self) -> Option<(f32, f32)> {
        match &self.load {
            Load::Ready(Picture::Raster { width, height, .. }) => {
                Some((*width as f32, *height as f32))
            }
            Load::Ready(Picture::Svg { tree, .. }) => {
                let size = tree.size();
                Some((size.width(), size.height()))
            }
            _ => None,
        }
    }

    /// The scale the picture is shown at in a viewport this large.
    fn scale(&self, viewport: Size<Pixels>) -> f32 {
        match self.zoom {
            Zoom::Scale(scale) => scale,
            Zoom::Fit => self.fit_scale(viewport),
        }
    }

    /// The room around the picture.
    fn padding(&self) -> f32 {
        match self.place {
            Place::Tab => PADDING,
            Place::Popup => POPUP_MARGIN,
        }
    }

    /// The scale of Fit: the whole picture in the viewport, never larger than it is.
    fn fit_scale(&self, viewport: Size<Pixels>) -> f32 {
        let Some((width, height)) = self.natural_size() else {
            return 1.;
        };
        let padding = self.padding();
        let room_w = (f32::from(viewport.width) - 2. * padding).max(1.);
        let room_h = (f32::from(viewport.height) - 2. * padding).max(1.);
        (room_w / width.max(1.))
            .min(room_h / height.max(1.))
            .min(1.)
    }

    /// The zoom the toolbar shows: where a glide goes.
    fn target_zoom(&self) -> Zoom {
        self.glide.as_ref().map_or(self.zoom, |glide| glide.target)
    }

    /// The point in the middle of the view, shown at `scale`: the scroll's coordinates over it.
    fn middle(&self, scale: f32) -> (f32, f32) {
        let viewport = self.viewport.get();
        let offset = self.scroll.offset();
        (
            (f32::from(viewport.width) / 2. - f32::from(offset.x)) / scale,
            (f32::from(viewport.height) / 2. - f32::from(offset.y)) / scale,
        )
    }

    /// Scrolls `middle` ([`Self::middle`]) back to the middle of the view at `scale`.
    fn center(&self, middle: (f32, f32), scale: f32) {
        let viewport = self.viewport.get();
        self.scroll.set_offset(point(
            px(f32::from(viewport.width) / 2. - middle.0 * scale).min(px(0.)),
            px(f32::from(viewport.height) / 2. - middle.1 * scale).min(px(0.)),
        ));
    }

    /// Zooms at once (the wheel, a pinch) to `scale`: the point of the picture under `position` (in
    /// the window) stays there; a picture smaller than the view stays in its middle.
    fn zoom_at(&mut self, scale: f32, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((width, height)) = self.natural_size() else {
            return;
        };
        let viewport = self.viewport.get();
        let old = self.scale(viewport);
        let scale = scale.clamp(MIN_ZOOM, MAX_ZOOM);
        let anchor = position - self.scroll.bounds().origin;
        let offset = self.scroll.offset();
        let padding = self.padding();
        let span = |natural: f32, viewport: Pixels| Span {
            natural,
            viewport: viewport.into(),
            padding,
        };
        let (across, down) = (span(width, viewport.width), span(height, viewport.height));
        // The spot the last step kept, while the pointer and the picture are where it left them.
        let near = |a: Pixels, b: Pixels| (a - b).abs() < px(0.5);
        let spot = match &self.hand {
            Some(hand)
                if hand.position == position
                    && hand.scale == old
                    && near(hand.offset.x, offset.x)
                    && near(hand.offset.y, offset.y) =>
            {
                hand.spot
            }
            _ => (
                across.point_at(anchor.x.into(), offset.x.into(), old),
                down.point_at(anchor.y.into(), offset.y.into(), old),
            ),
        };
        let offset = point(
            px(across.offset_for(spot.0, anchor.x.into(), scale)),
            px(down.offset_for(spot.1, anchor.y.into(), scale)),
        );
        self.zoom = Zoom::Scale(scale);
        self.scroll.set_offset(offset);
        self.hand = Some(HandZoom {
            position,
            spot,
            scale,
            offset,
        });
        cx.notify();
    }

    /// A zoom step of a key, a button or the menu: the picture glides to it ([`ZoomGlide`]).
    fn zoom_to(&mut self, zoom: Zoom, cx: &mut Context<Self>) {
        let viewport = self.viewport.get();
        let from = self.scale(viewport);
        let (to, zoom) = match zoom {
            Zoom::Fit => (self.fit_scale(viewport), Zoom::Fit),
            Zoom::Scale(scale) => {
                let scale = scale.clamp(MIN_ZOOM, MAX_ZOOM);
                (scale, Zoom::Scale(scale))
            }
        };
        let glide = ZoomGlide {
            from,
            to,
            target: zoom,
            since: Instant::now(),
            middle: self.middle(from),
        };
        let far = (to / from - 1.).abs() > 0.001;
        self.glide = Some(glide);
        if !far || !motion::enabled() {
            self.settle_zoom();
        }
        cx.notify();
    }

    /// Moves a zoom glide on to this frame (asking for the next one while it runs).
    fn advance_zoom(&mut self, window: &Window) {
        let Some(glide) = &self.glide else {
            return;
        };
        let (scale, done) = glide.at();
        if done {
            return self.settle_zoom();
        }
        self.zoom = Zoom::Scale(scale);
        self.center(glide.middle, scale);
        window.request_animation_frame();
    }

    /// Ends a zoom glide where it goes: the hand takes over (a drag, the wheel), or it is done.
    fn settle_zoom(&mut self) {
        let Some(glide) = self.glide.take() else {
            return;
        };
        self.zoom = glide.target;
        match glide.target {
            Zoom::Fit => self.scroll.set_offset(Point::default()),
            Zoom::Scale(scale) => self.center(glide.middle, scale),
        }
    }

    /// The scale zoom steps count from: where a glide goes, so quick presses don't lag behind.
    fn step_base(&self) -> f32 {
        match &self.glide {
            Some(glide) => glide.to,
            None => self.scale(self.viewport.get()),
        }
    }

    pub(crate) fn zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        let next = zoom_step(self.step_base(), true);
        self.zoom_to(Zoom::Scale(next), cx);
    }

    pub(crate) fn zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        let next = zoom_step(self.step_base(), false);
        self.zoom_to(Zoom::Scale(next), cx);
    }

    pub(crate) fn actual_size(&mut self, _: &ActualSize, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom_to(Zoom::Scale(1.), cx);
    }

    pub(crate) fn fit_to_window(
        &mut self,
        _: &FitToWindow,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.zoom_to(Zoom::Fit, cx);
    }

    /// ⌘ with the wheel or the trackpad zooms around the pointer; otherwise the wheel scrolls.
    /// Either is the hand: a zoom glide stops where it is (⌘ — zooming on from there) or ends at
    /// its step. On Windows a touchpad's pinch comes this way, as Ctrl with the wheel.
    fn on_wheel(&mut self, event: &ScrollWheelEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !event.modifiers.secondary() {
            self.settle_zoom();
            return;
        }
        self.glide = None;
        let delta = event.delta.pixel_delta(px(20.));
        let step = f32::from(delta.y).clamp(-60., 60.);
        if step == 0. {
            return;
        }
        let scale = self.scale(self.viewport.get());
        self.zoom_at(wheel_zoom(scale, step), event.position, cx);
        cx.stop_propagation();
        window.refresh();
    }

    /// A pinch on the trackpad zooms around the point under the fingers, as photo viewers do, and
    /// the zoom stays where the fingers leave it. A zoom glide stops where it is, as for the wheel.
    fn on_pinch(&mut self, event: &PinchEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if event.delta == 0. || !event.delta.is_finite() {
            return;
        }
        self.glide = None;
        let scale = self.scale(self.viewport.get());
        self.zoom_at(pinch_zoom(scale, event.delta), event.position, cx);
        window.refresh();
    }

    /// A press starts a drag: anywhere in the tab, on the picture in the popup (the popup keeps the
    /// focus, and the press doesn't reach the area beside the picture, which would close it).
    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.place {
            Place::Tab => window.focus(&self.focus_handle),
            Place::Popup => cx.stop_propagation(),
        }
        self.settle_zoom();
        self.pan = Some(Pan {
            start: event.position,
            offset: self.scroll.offset(),
        });
        cx.notify();
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(pan) = &self.pan else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.pan = None;
            return cx.notify();
        }
        let max = self.scroll.max_offset();
        let offset = pan.offset + (event.position - pan.start);
        self.scroll.set_offset(point(
            offset.x.clamp(-max.width, px(0.)),
            offset.y.clamp(-max.height, px(0.)),
        ));
        cx.notify();
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.pan = None;
        cx.notify();
    }

    /// The SVG drawn for `scale` device pixels per unit: the drawing in hand while a sharper one
    /// is being drawn in the background.
    fn svg_image(&mut self, scale: f32, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let Load::Ready(Picture::Svg {
            tree,
            raster,
            drawing,
        }) = &mut self.load
        else {
            return None;
        };
        let current = raster.as_ref().map(|(scale, _)| *scale);
        let close = |a: f32, b: f32| (a / b - 1.).abs() < 0.02;
        let wanted_differs = current.is_none_or(|current| !close(current, scale));
        let already_drawing = drawing.as_ref().is_some_and(|(at, _)| close(*at, scale));
        if wanted_differs && !already_drawing {
            let tree = tree.clone();
            let task = cx.spawn(async move |this, cx| {
                let image = cx
                    .background_spawn(async move { draw_svg(&tree, scale) })
                    .await;
                this.update(cx, |this, cx| {
                    if let Load::Ready(Picture::Svg {
                        raster, drawing, ..
                    }) = &mut this.load
                    {
                        if drawing.as_ref().is_some_and(|(at, _)| *at == scale) {
                            *drawing = None;
                        }
                        if let Some(image) = image
                            && let Some((_, old)) = raster.replace((scale, image))
                        {
                            cx.drop_image(old, None);
                        }
                    }
                    cx.notify();
                })
                .ok();
            });
            *drawing = Some((scale, task));
        }
        raster.as_ref().map(|(_, image)| image.clone())
    }

    fn show_text(&mut self, _: &ShowText, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.path().filter(|path| is_svg(path)) {
            cx.emit(ImageViewEvent::EditAsText(path.to_path_buf()));
        }
    }

    /// What the toolbar says of the picture: its size, the file's (or the bytes') size and the
    /// format — "1280 × 800 px · 245 KB · PNG".
    pub(crate) fn details(&self) -> String {
        let mut details: Vec<String> = Vec::new();
        if let Some((width, height)) = self.natural_size() {
            details.push(trf(
                "{0} × {1} px",
                &[
                    &format!("{}", width.round()),
                    &format!("{}", height.round()),
                ],
            ));
        }
        if self.bytes > 0 {
            details.push(format_size(self.bytes));
        }
        if !self.format.is_empty() {
            details.push(self.format.to_string());
        }
        details.join(" · ")
    }

    /// The scale a toolbar shows when it is drawn before the picture (the popup's): where a zoom
    /// glide goes, as the glide's last frame redraws only the picture.
    pub(crate) fn target_scale(&self) -> f32 {
        self.step_base()
    }

    /// Fit, 1:1 and − 100 % + of `view` (this one): the tab's toolbar and the popup's. `scale` is
    /// the zoom the percent shows.
    pub(crate) fn zoom_controls(
        &self,
        view: &Entity<Self>,
        scale: f32,
        ui: UiColors,
        cx: &App,
    ) -> [gpui::AnyElement; 6] {
        let zoom = self.target_zoom();
        let fit = zoom == Zoom::Fit;
        let actual = zoom == Zoom::Scale(1.);
        let percent = format!("{}%", (scale * 100.).round());
        let on = |view: &Entity<Self>, act: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let view = view.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                view.update(cx, |view, cx| act(view, window, cx))
            }
        };
        [
            ui::toggle_button("image-fit", IconName::Fit, fit, ui)
                .tooltip(ui::tooltip(tr("Fit to Window"), None))
                .on_click(on(view, |view, window, cx| {
                    view.fit_to_window(&FitToWindow, window, cx)
                }))
                .into_any_element(),
            div()
                .id("image-actual-size")
                .flex_none()
                .h(px(ui::ICON_BUTTON_SIZE))
                .px_2()
                .flex()
                .items_center()
                .rounded(px(ui::RADIUS_SM))
                .text_color(if actual {
                    ui.accent_text
                } else {
                    ui.text_muted
                })
                .when(actual, |button| button.bg(ui.accent_soft))
                .when(!actual, |button| {
                    button.hover(move |style| style.bg(ui.hover))
                })
                .cursor_pointer()
                .child("1:1")
                .tooltip(ui::tooltip(tr("Actual Size"), None))
                .on_click(on(view, |view, window, cx| {
                    view.actual_size(&ActualSize, window, cx)
                }))
                .into_any_element(),
            div()
                .w(px(1.))
                .h(px(16.))
                .mx_1()
                .bg(ui.divider)
                .into_any_element(),
            ui::icon_button("image-zoom-out", IconName::Minus, ui)
                .tooltip(ui::tooltip(tr("Zoom Out"), ui::shortcut_for(&ZoomOut, cx)))
                .on_click(on(view, |view, window, cx| {
                    view.zoom_out(&ZoomOut, window, cx)
                }))
                .into_any_element(),
            // On one line whatever the interface's scale: "200%" mustn't wrap onto the details.
            div()
                .flex_none()
                .min_w(px(44.))
                .flex()
                .justify_center()
                .whitespace_nowrap()
                .text_color(ui.text_muted)
                .child(percent)
                .into_any_element(),
            ui::icon_button("image-zoom-in", IconName::Plus, ui)
                .tooltip(ui::tooltip(tr("Zoom In"), ui::shortcut_for(&ZoomIn, cx)))
                .on_click(on(view, |view, window, cx| {
                    view.zoom_in(&ZoomIn, window, cx)
                }))
                .into_any_element(),
        ]
    }

    fn render_toolbar(&self, scale: f32, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let file_path = self.path().map(Path::to_path_buf);
        let svg_file = file_path.as_ref().filter(|path| is_svg(path)).cloned();
        let reveal_label = if cfg!(target_os = "windows") {
            tr("Show in Explorer")
        } else {
            tr("Show in Finder")
        };
        div()
            .flex_none()
            .h(px(34.))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(theme::TEXT_SM))
            .children(self.zoom_controls(&cx.entity(), scale, ui, cx))
            .child(div().flex_1())
            .child(
                div()
                    .text_color(ui.dim)
                    .whitespace_nowrap()
                    .child(self.details()),
            )
            .child(div().w_1())
            .child(
                ui::icon_button("image-tab-save", IconName::Download, ui)
                    .tooltip(ui::tooltip(tr("Save As…"), None))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.source.clone().save_as(window, cx)
                    })),
            )
            .when_some(file_path, |bar, path| {
                let reveal_path = path.clone();
                bar.child(
                    ui::icon_button("image-tab-reveal", IconName::FolderOpen, ui)
                        .tooltip(ui::tooltip(reveal_label, None))
                        .on_click(move |_, _, cx| {
                            crate::plugins::conversation::reveal_path(&reveal_path, cx);
                        }),
                )
                .child(
                    ui::icon_button("image-tab-open", IconName::LayoutEditor, ui)
                        .tooltip(ui::tooltip(tr("Open"), None))
                        .on_click(move |_, _, cx| {
                            crate::plugins::conversation::open_with_system(&path, cx);
                        }),
                )
            })
            .when_some(svg_file, |bar, path| {
                bar.child(div().w_2()).child(svg_switch(
                    "image-svg",
                    false,
                    ui,
                    cx.listener(move |_, _, _, cx| {
                        cx.emit(ImageViewEvent::EditAsText(path.clone()))
                    }),
                    |_, _, _| {},
                ))
            })
    }
}

impl Focusable for ImageView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ImageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // The largest display's size in device pixels: what a raster picture is kept at.
        let factor = window.scale_factor();
        self.display = cx.displays().iter().fold((0, 0), |(w, h), display| {
            let size = display.bounds().size;
            (
                w.max((f32::from(size.width) * factor).ceil() as u32),
                h.max((f32::from(size.height) * factor).ceil() as u32),
            )
        });
        if matches!(self.load, Load::Idle) {
            self.load = Load::Loading;
            self.load(cx);
        }
        self.advance_zoom(window);
        let viewport = self.viewport.get();
        let scale = self.scale(viewport);
        // A picture that came fades in: on its own, or over the one a reload replaced.
        let appear = self
            .appeared
            .map_or(1., |since| motion::animate(since, motion::FADE, window));
        if appear >= 1. {
            self.appeared = None;
            if let Some(old) = self.previous.take() {
                cx.drop_image(old, Some(window));
            }
        }
        let previous = self.previous.clone();
        let body = match &self.load {
            Load::Idle | Load::Loading => {
                message(tr("Loading…").to_string(), ui).into_any_element()
            }
            Load::Failed(error) => {
                message(format!("{}\n{error}", tr("Couldn't show the picture")), ui)
                    .into_any_element()
            }
            Load::Ready(_) => {
                let (width, height) = self.natural_size().unwrap_or((1., 1.));
                let shown = size(px(width * scale), px(height * scale));
                let image = match &self.load {
                    Load::Ready(Picture::Raster { .. }) => {
                        // While a zoom glides, the larger end decides.
                        let sharp = self
                            .glide
                            .as_ref()
                            .map_or(scale, |glide| glide.from.max(glide.to));
                        self.raster_image(width * sharp * window.scale_factor(), cx)
                    }
                    _ => {
                        // While a zoom glides, the SVG is drawn once, for the larger end.
                        let sharp = self
                            .glide
                            .as_ref()
                            .map_or(scale, |glide| glide.from.max(glide.to));
                        let device = (sharp * window.scale_factor())
                            .min(MAX_RASTER / width.max(height).max(1.));
                        self.svg_image(device, cx)
                    }
                };
                let padding = self.padding();
                let content = size(
                    shown.width.max(viewport.width - px(2. * padding)) + px(2. * padding),
                    shown.height.max(viewport.height - px(2. * padding)) + px(2. * padding),
                );
                let large = f32::from(shown.width) + 2. * padding > f32::from(viewport.width)
                    || f32::from(shown.height) + 2. * padding > f32::from(viewport.height);
                let grab = |element: gpui::Div| match (large, self.pan.is_some()) {
                    (false, _) => element,
                    (true, false) => element.cursor_grab(),
                    (true, true) => element.cursor_grabbing(),
                };
                let popup = self.place == Place::Popup;
                // In the popup the picture is a card of its own: rounded, over the popover's
                // surface (a transparent picture shows that, not the shadow), lifted by its shadow.
                let rounded = if popup { POPUP_RADIUS } else { 0. };
                let crossfade = previous.is_some();
                let picture = div()
                    .relative()
                    .flex_none()
                    .w(shown.width)
                    .h(shown.height)
                    .when(popup, |picture| {
                        grab(
                            picture
                                .rounded(px(rounded))
                                .bg(ui.elevated)
                                .shadow(ui::popover_shadow(ui)),
                        )
                        .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    })
                    .when(appear < 1. && !crossfade, |picture| picture.opacity(appear))
                    .child(checkerboard(ui, rounded).absolute().size_full())
                    .children(previous.map(|image| {
                        img(gpui::ImageSource::Render(image))
                            .absolute()
                            .size_full()
                            .rounded(px(rounded))
                            .object_fit(ObjectFit::Fill)
                            .opacity(1. - appear)
                    }))
                    .children(image.map(|image| {
                        img(gpui::ImageSource::Render(image))
                            .absolute()
                            .size_full()
                            .rounded(px(rounded))
                            .object_fit(ObjectFit::Fill)
                            .when(crossfade, |image| image.opacity(appear))
                    }));
                let content = div()
                    .w(content.width)
                    .h(content.height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_scroll_wheel(cx.listener(Self::on_wheel))
                    .on_pinch(cx.listener(Self::on_pinch))
                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up));
                // The tab drags the picture from anywhere; the popup closes on a press beside it.
                let content = if popup {
                    content.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, _, cx| cx.emit(ImageViewEvent::Dismiss)),
                    )
                } else {
                    grab(content).on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                };
                div()
                    .id("image-scroll")
                    .absolute()
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&self.scroll)
                    .child(content.id("image-content").child(picture))
                    .into_any_element()
            }
        };
        let measured = self.viewport.clone();
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::actual_size))
            .on_action(cx.listener(Self::fit_to_window))
            .when(self.path().is_some_and(is_svg), |view| {
                view.on_action(cx.listener(Self::show_text))
            })
            .size_full()
            .flex()
            .flex_col()
            .text_color(ui.foreground)
            .when(self.place == Place::Tab, |view| {
                view.child(self.render_toolbar(scale, ui, cx))
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                if measured.get() != bounds.size {
                                    measured.set(bounds.size);
                                    window.refresh();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(body),
            )
    }
}
