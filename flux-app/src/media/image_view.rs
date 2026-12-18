//! Pictures in an editor tab (part 10.2): image files — PNG, JPEG, GIF, WebP, BMP, ICO, TIFF, SVG —
//! and Claude's pictures from the chat (a thumbnail clicked). The picture fits the tab at first (a
//! small one keeps its size), ⌘= / ⌘− zoom, ⌘ with the wheel and a pinch on the trackpad zoom
//! around the pointer, 1:1 shows it pixel for point, a checkerboard shows through transparency,
//! and a large one is looked around by scrolling or dragging. Raster pictures are decoded once in
//! the background; an SVG is drawn by resvg at the size it is shown, so it stays sharp at any zoom.
//! An SVG file is text as well: Text / Preview in the toolbar switch between this tab and the
//! file's editor tab (JetBrains IDEs have the pair).
//!
//! The picture popup (`image_popup`) shows Claude's pictures with the same view, bare
//! ([`Place::Popup`]): no toolbar of its own, a wider margin, the picture rounded and lifted by a
//! shadow, and a click beside it closes the popup.

use std::cell::Cell;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, LazyLock};
use std::time::{Instant, SystemTime};

use gpui::{
    App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla, KeyBinding,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, PinchEvent, Pixels,
    Point, RenderImage, ScrollHandle, ScrollWheelEvent, SharedString, Size, Subscription, Task,
    Window, actions, canvas, div, fill, img, point, prelude::*, px, size,
};
use resvg::{tiny_skia, usvg};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::motion;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};

pub const CONTEXT: &str = "ImageView";

/// Zoom steps of ⌘= / ⌘−, as image viewers have them.
const STEPS: &[f32] = &[
    0.05, 0.1, 0.25, 0.33, 0.5, 0.67, 0.75, 1., 1.25, 1.5, 2., 3., 4., 6., 8., 12., 16., 24., 32.,
];
const MIN_ZOOM: f32 = 0.02;
/// A zoom step goes at least this much further (a ratio): from a Fit just short of a step (67 %
/// against 0.67), the step itself would look as if the key did nothing.
const STEP_GAP: f32 = 1.05;
const MAX_ZOOM: f32 = 32.;
/// Room around the picture inside the tab.
const PADDING: f32 = 16.;
/// Room around the picture in the popup: the popup's toolbar and arrows sit in it.
const POPUP_MARGIN: f32 = 64.;
/// The rounding of the picture in the popup.
const POPUP_RADIUS: f32 = ui::RADIUS_MD;
/// A side of a checkerboard square.
const CELL: f32 = 8.;
/// The largest side of an SVG drawn for the screen: beyond it the drawing is stretched.
const MAX_RASTER: f32 = 8192.;
/// How often a view holding a picture looks whether it is still drawn.
const WATCH_EVERY: std::time::Duration = std::time::Duration::from_secs(5);
/// How long a picture out of sight stays decoded: switching tabs back and forth doesn't read it
/// again, a tab left behind lets it go.
const HIDDEN_RELEASE: std::time::Duration = std::time::Duration::from_secs(30);

actions!(
    image_view,
    [
        /// The picture larger (the next zoom step).
        ZoomIn,
        /// The picture smaller.
        ZoomOut,
        /// One pixel of the picture to one point of the screen.
        ActualSize,
        /// The whole picture in the tab (never larger than it is).
        FitToWindow,
        /// An SVG file's picture: its text, in the file's editor tab.
        ShowText,
        /// An SVG file's text: its picture (the window handles it while an SVG's text is active).
        ShowPreview,
    ]
);

/// UI scenarios can't click a chat's thumbnail: this opens the picture of
/// `FLUX_SCENARIO_PREVIEW_IMAGE` as a chat's picture would come (bytes and a name).
#[cfg(feature = "scenario")]
pub mod scenario {
    gpui::actions!(image_view, [PreviewScenarioImage]);
}

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-=", ZoomIn, Some(CONTEXT)),
            KeyBinding::new("cmd-+", ZoomIn, Some(CONTEXT)),
            KeyBinding::new("cmd-shift-=", ZoomIn, Some(CONTEXT)),
            KeyBinding::new("cmd--", ZoomOut, Some(CONTEXT)),
        ],
    );
    // The popup shows its pictures with this view: its keys come along.
    crate::media::image_popup::init(cx);
}

/// What an image tab shows.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageSource {
    /// A file on disk.
    File(PathBuf),
    /// A picture of the conversation (pasted, attached, returned by a tool): a name for the tab,
    /// its media type ("image/png") and its bytes.
    Bytes {
        name: String,
        media_type: String,
        data: Arc<[u8]>,
    },
}

impl ImageSource {
    fn name(&self) -> String {
        match self {
            ImageSource::File(path) => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string()),
            ImageSource::Bytes { name, .. } => name.clone(),
        }
    }

    fn save_to(&self, target: &Path) -> std::io::Result<()> {
        match self {
            Self::Bytes { data, .. } => std::fs::write(target, data),
            Self::File(source) => {
                // A user can choose the original file in Save As. Copying onto itself
                // can truncate the source on some platforms.
                if target.exists() && source.canonicalize()? == target.canonicalize()? {
                    return Ok(());
                }
                std::fs::copy(source, target).map(|_| ())
            }
        }
    }

    pub(crate) fn save_as<V: 'static>(self, window: &mut Window, cx: &mut Context<V>) {
        let target = cx.prompt_for_new_path(&default_save_directory(), Some(&self.name()));
        cx.spawn_in(window, async move |_, cx| {
            if let Ok(Ok(Some(target))) = target.await {
                let saved = cx
                    .background_executor()
                    .spawn(async move { self.save_to(&target) })
                    .await;
                if let Err(error) = saved {
                    log::warn!("couldn't save the image: {error}");
                }
            }
        })
        .detach();
    }
}

/// A file Flux shows as a picture rather than as text (by its extension).
pub fn is_image(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    matches!(
        extension.as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tif" | "tiff" | "svg")
    )
}

/// An SVG file: a picture with a text of its own.
pub fn is_svg(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImageViewEvent {
    /// Text in the toolbar of an SVG file: the file in its editor tab.
    EditAsText(PathBuf),
    /// A click beside the picture in the popup ([`Place::Popup`]): it closes.
    Dismiss,
}

/// Where the picture is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// An editor tab: the toolbar on top, the picture on the island.
    Tab,
    /// The picture popup (`image_popup`): bare over the window's veil — the popup draws the
    /// toolbar — rounded and lifted by a shadow; a press on the picture drags it, beside it closes
    /// the popup ([`ImageViewEvent::Dismiss`]). The focus stays with the popup.
    Popup,
}

/// How large the picture is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Zoom {
    /// The whole picture in the tab, never larger than 100 %.
    Fit,
    Scale(f32),
}

/// A decoded picture.
enum Picture {
    Raster {
        /// The picture for the screen: no larger than the largest display (a larger one is shrunk
        /// to fit it), what Fit and smaller zooms show ([`display_size`]). An animation keeps its
        /// own size.
        image: Arc<RenderImage>,
        /// The picture's own size.
        width: u32,
        height: u32,
        /// The picture at its own size, while the zoom shows it larger than `image` (toward 1:1):
        /// decoded in the background (`image`, scaled, shows meanwhile), dropped on zooming out
        /// and when the view is out of sight.
        full: Option<Arc<RenderImage>>,
        loading_full: Option<Task<()>>,
    },
    Svg {
        tree: Arc<usvg::Tree>,
        /// The drawing at the scale it was drawn for, in device pixels per SVG unit.
        raster: Option<(f32, Arc<RenderImage>)>,
        /// A drawing at another scale on its way.
        drawing: Option<(f32, Task<()>)>,
    },
}

enum Load {
    /// Not read yet: a tab restored or opened behind others reads its picture when first shown,
    /// and goes back here once out of sight for [`HIDDEN_RELEASE`].
    Idle,
    Loading,
    Ready(Picture),
    Failed(String),
}

/// What reading and decoding gave.
struct Loaded {
    picture: Result<Decoded, String>,
    bytes: u64,
    format: &'static str,
    modified: Option<SystemTime>,
}

enum Decoded {
    /// The picture (shrunk to fit the size asked for) and its own size.
    Raster(Arc<RenderImage>, u32, u32),
    Svg(Arc<usvg::Tree>),
}

/// A drag that moves a large picture: where it started and the scroll it had then.
struct Pan {
    start: Point<Pixels>,
    offset: Point<Pixels>,
}

/// A zoom step on its way (⌘= / ⌘−, 1:1, Fit — keys, buttons, the menu): the scale glides from
/// `from` to `to` ([`motion::SMOOTH`]), the point of the picture in the middle of the view staying
/// there. The wheel and the trackpad zoom by hand, at once: they don't glide.
struct ZoomGlide {
    from: f32,
    to: f32,
    /// The zoom once the glide has ended (Fit stays Fit as the tab is resized).
    target: Zoom,
    since: Instant,
    /// The point in the middle of the view, as [`ImageView::middle`] has it.
    middle: (f32, f32),
}

impl ZoomGlide {
    /// The scale now, and whether the glide has ended (at once with animations off). The scale
    /// moves evenly in ratio: each part of the way looks as large as the last.
    fn at(&self) -> (f32, bool) {
        let (t, done) = motion::SMOOTH.at(self.since.elapsed());
        if done {
            (self.to, true)
        } else {
            (self.from * (self.to / self.from).powf(t), false)
        }
    }
}

/// A zoom by hand under way (the wheel, a pinch): the spot of the picture (in its own pixels) it
/// keeps under the pointer, and the zoom and the scroll it left. While nothing else has moved the
/// picture and the pointer stays, the next step keeps the same spot: a picture with room beside it
/// can't follow the pointer at first, and the spot comes back under it as the picture grows.
struct HandZoom {
    position: Point<Pixels>,
    spot: (f32, f32),
    scale: f32,
    offset: Point<Pixels>,
}

pub struct ImageView {
    source: ImageSource,
    place: Place,
    title: SharedString,
    focus_handle: FocusHandle,
    scroll: ScrollHandle,
    load: Load,
    zoom: Zoom,
    /// The size of the area the picture is shown in, as last drawn.
    viewport: Rc<Cell<Size<Pixels>>>,
    pan: Option<Pan>,
    /// The size of the file (or the bytes), "PNG"… — for the toolbar.
    bytes: u64,
    format: &'static str,
    /// When the file was last written, as read: a change on disk reads it again.
    modified: Option<SystemTime>,
    /// The text of an SVG being edited in its tab, shown instead of the file's (live preview).
    text: Option<String>,
    /// When the picture in sight came: it fades in ([`motion::FADE`]) — on its own after
    /// "Loading…", over the picture it replaced after a reload. `None` once in place.
    appeared: Option<Instant>,
    /// The picture a reload replaced, fading out under the new one.
    previous: Option<Arc<RenderImage>>,
    glide: Option<ZoomGlide>,
    hand: Option<HandZoom>,
    /// The largest size a raster picture is kept at for the screen (device pixels): the largest
    /// display's, as last drawn.
    display: (u32, u32),
    /// Watches whether the view is still drawn while it holds a picture ([`Self::watch`]).
    _watch: Option<Task<()>>,
    _loading: Option<Task<()>>,
    _release: Subscription,
}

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

/// Text | Preview — an SVG file's two views; `text` — which one is in sight. The SVG editor's bar
/// in the workspace shows the same pair.
pub fn svg_switch(
    id: &'static str,
    text: bool,
    ui: UiColors,
    on_text: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    on_preview: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let segment = move |label: SharedString, on: bool| {
        div()
            .h(px(22.))
            .px_2()
            .flex()
            .items_center()
            .rounded(px(ui::RADIUS_XS))
            .text_size(px(theme::TEXT_SM))
            .when(on, |segment| {
                segment.bg(ui.pressed).text_color(ui.foreground)
            })
            .when(!on, |segment| {
                segment
                    .text_color(ui.text_muted)
                    .cursor_pointer()
                    .hover(move |style| style.text_color(ui.foreground))
            })
            .child(label)
    };
    div()
        .id(id)
        .flex_none()
        .p(px(2.))
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(ui::RADIUS_SM))
        .border_1()
        .border_color(ui.input_border)
        .child(
            segment(tr("Text").into(), text)
                .id(SharedString::from(format!("{id}-text")))
                .on_click(on_text),
        )
        .child(
            segment(tr("Preview").into(), !text)
                .id(SharedString::from(format!("{id}-preview")))
                .on_click(on_preview),
        )
}

/// The zoom step after `scale`: the next larger one (`up`) or the next smaller one.
fn zoom_step(scale: f32, up: bool) -> f32 {
    if up {
        STEPS
            .iter()
            .copied()
            .find(|step| *step > scale * STEP_GAP)
            .unwrap_or(MAX_ZOOM)
    } else {
        STEPS
            .iter()
            .rev()
            .copied()
            .find(|step| *step < scale / STEP_GAP)
            .unwrap_or(MIN_ZOOM)
    }
}

/// The scale after ⌘ with the wheel moved `step` pixels (up — larger): about 10 % a line of a
/// mouse's wheel (20 px); a trackpad's small steps, and a touchpad pinch's on Windows, zoom as
/// little as they move. In ratio: the way back ends where it started, however it is split.
fn wheel_zoom(scale: f32, step: f32) -> f32 {
    (scale * (step / 200.).exp()).clamp(MIN_ZOOM, MAX_ZOOM)
}

/// The scale after a step of a pinch that magnifies by `delta` (0.05 — 5 % larger).
fn pinch_zoom(scale: f32, delta: f32) -> f32 {
    (scale * (1. + delta).max(0.)).clamp(MIN_ZOOM, MAX_ZOOM)
}

/// Where Save As… starts: the Downloads folder when present, else the user's home folder.
pub(crate) fn default_save_directory() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let downloads = home.join("Downloads");
    if downloads.is_dir() { downloads } else { home }
}

/// The picture along one axis as [`ImageView::render`] lays it out: its own length, the view's,
/// and the room on either side.
#[derive(Debug, Clone, Copy)]
struct Span {
    natural: f32,
    viewport: f32,
    padding: f32,
}

impl Span {
    /// The scrolled content's length at `scale`, and where the picture starts in it: in the middle
    /// while the picture is smaller than the view less the room, else after the room.
    fn content(self, scale: f32) -> (f32, f32) {
        let shown = self.natural * scale;
        let content = shown.max(self.viewport - 2. * self.padding) + 2. * self.padding;
        (content, (content - shown) / 2.)
    }

    /// The point of the picture (in its own pixels) at `anchor` from the view's start, the
    /// content scrolled by `offset` (0 or less) and the picture shown at `scale`.
    fn point_at(self, anchor: f32, offset: f32, scale: f32) -> f32 {
        (anchor - offset - self.content(scale).1) / scale
    }

    /// The scroll offset that brings `spot` of the picture (in its own pixels) to `anchor` with the
    /// picture at `scale`, as far as the content lets it: a picture smaller than the view stays in
    /// its middle.
    fn offset_for(self, spot: f32, anchor: f32, scale: f32) -> f32 {
        let (content, start) = self.content(scale);
        (anchor - start - spot * scale).clamp((self.viewport - content).min(0.), 0.)
    }
}

/// "12 KB", "1.4 MB", "830 B".
fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.;
    let value = bytes as f64;
    if value < KB {
        trf("{0} B", &[&bytes.to_string()])
    } else if value < KB * KB {
        trf("{0} KB", &[&format!("{:.0}", value / KB)])
    } else {
        trf("{0} MB", &[&format!("{:.1}", value / KB / KB)])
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

/// A line in the middle of the tab (loading, an error).
fn message(text: String, ui: UiColors) -> impl IntoElement {
    div()
        .absolute()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(text)
}

/// Squares behind a picture with transparency; only those in sight are painted. A picture with
/// `rounded` corners (the popup's) has a background of its own instead of the darker squares, and
/// the lighter ones keep out of its corners: gpui clips children to rectangles only.
fn checkerboard(ui: UiColors, rounded: f32) -> gpui::Canvas<()> {
    let light: Hsla = UiColors::tint(ui.foreground, 0.10);
    let dark: Hsla = UiColors::tint(ui.foreground, 0.04);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let visible = bounds.intersect(&window.content_mask().bounds);
            if visible.size.width <= px(0.) || visible.size.height <= px(0.) {
                return;
            }
            if rounded <= 0. {
                window.paint_quad(fill(visible, dark));
            }
            let first_column = ((visible.left() - bounds.left()) / px(CELL)).floor() as i64;
            let last_column = ((visible.right() - bounds.left()) / px(CELL)).ceil() as i64;
            let first_row = ((visible.top() - bounds.top()) / px(CELL)).floor() as i64;
            let last_row = ((visible.bottom() - bounds.top()) / px(CELL)).ceil() as i64;
            for row in first_row..last_row {
                for column in first_column..last_column {
                    if (row + column) % 2 != 0 {
                        continue;
                    }
                    let origin = point(
                        bounds.left() + px(column as f32 * CELL),
                        bounds.top() + px(row as f32 * CELL),
                    );
                    let cell = gpui::Bounds::new(origin, size(px(CELL), px(CELL)));
                    if rounded > 0. && in_corner(cell.intersect(&bounds), bounds, rounded) {
                        continue;
                    }
                    let cell = cell.intersect(&visible);
                    if cell.size.width > px(0.) && cell.size.height > px(0.) {
                        window.paint_quad(fill(cell, light));
                    }
                }
            }
        },
    )
}

/// Whether `cell` reaches into a corner of `bounds` rounded by `radius`.
fn in_corner(cell: gpui::Bounds<Pixels>, bounds: gpui::Bounds<Pixels>, radius: f32) -> bool {
    let radius = px(radius);
    let side = cell.left() < bounds.left() + radius || cell.right() > bounds.right() - radius;
    let end = cell.top() < bounds.top() + radius || cell.bottom() > bounds.bottom() - radius;
    side && end
}

// --- Reading and decoding (background) ---

/// `display`: the largest size a still raster picture is kept at (`None`: its own size).
fn read(source: &ImageSource, text: Option<String>, display: Option<(u32, u32)>) -> Loaded {
    let (bytes, modified, svg): (Vec<u8>, Option<SystemTime>, bool) = match source {
        ImageSource::File(path) => {
            let svg = is_svg(path);
            let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            let bytes = match text {
                Some(text) if svg => text.into_bytes(),
                _ => match std::fs::read(path) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        return Loaded {
                            picture: Err(error.to_string()),
                            bytes: 0,
                            format: "",
                            modified,
                        };
                    }
                },
            };
            (bytes, modified, svg)
        }
        ImageSource::Bytes {
            media_type, data, ..
        } => (data.to_vec(), None, media_type.contains("svg")),
    };
    let size = bytes.len() as u64;
    if svg {
        return Loaded {
            picture: parse_svg(&bytes).map(Decoded::Svg),
            bytes: size,
            format: "SVG",
            modified,
        };
    }
    let format = image::guess_format(&bytes).ok();
    Loaded {
        picture: decode_raster(&bytes, format, display),
        bytes: size,
        format: format.map_or("", format_name),
        modified,
    }
}

fn format_name(format: image::ImageFormat) -> &'static str {
    match format {
        image::ImageFormat::Png => "PNG",
        image::ImageFormat::Jpeg => "JPEG",
        image::ImageFormat::Gif => "GIF",
        image::ImageFormat::WebP => "WebP",
        image::ImageFormat::Bmp => "BMP",
        image::ImageFormat::Ico => "ICO",
        image::ImageFormat::Tiff => "TIFF",
        _ => "",
    }
}

/// A raster picture as gpui draws it: BGRA frames (all of a GIF's, it plays).
fn decode_raster(
    bytes: &[u8],
    format: Option<image::ImageFormat>,
    display: Option<(u32, u32)>,
) -> Result<Decoded, String> {
    use image::AnimationDecoder;
    let mut own_size = None;
    let frames: Vec<image::Frame> = if format == Some(image::ImageFormat::Gif) {
        let decoder =
            image::codecs::gif::GifDecoder::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
        decoder
            .into_frames()
            .collect_frames()
            .map_err(|e| e.to_string())?
    } else {
        let image = match format {
            Some(format) => image::load_from_memory_with_format(bytes, format),
            None => image::load_from_memory(bytes),
        }
        .map_err(|e| e.to_string())?;
        own_size = Some((image.width(), image.height()));
        let image = match display.and_then(|room| display_size(image.width(), image.height(), room))
        {
            Some((width, height)) => image.thumbnail_exact(width, height),
            None => image,
        };
        vec![image::Frame::new(image.into_rgba8())]
    };
    let mut frames = frames;
    let Some(first) = frames.first() else {
        return Err("no frames".to_string());
    };
    let (width, height) = own_size.unwrap_or_else(|| first.buffer().dimensions());
    for frame in &mut frames {
        for pixel in frame.buffer_mut().as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    Ok(Decoded::Raster(
        Arc::new(RenderImage::new(frames)),
        width,
        height,
    ))
}

/// The size a `width`×`height` picture is kept at for a screen of `room` device pixels: shrunk to
/// fit it whole, `None` when it fits already (or the screen isn't known yet).
fn display_size(width: u32, height: u32, room: (u32, u32)) -> Option<(u32, u32)> {
    if room.0 == 0 || room.1 == 0 || (width <= room.0 && height <= room.1) {
        return None;
    }
    let ratio = (room.0 as f64 / width as f64).min(room.1 as f64 / height as f64);
    Some((
        ((width as f64 * ratio).round() as u32).max(1),
        ((height as f64 * ratio).round() as u32).max(1),
    ))
}

/// The fonts an SVG's text is set in: the system's, loaded once.
static FONTS: LazyLock<Arc<usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_system_fonts();
    Arc::new(fonts)
});

fn parse_svg(bytes: &[u8]) -> Result<Arc<usvg::Tree>, String> {
    let options = usvg::Options {
        fontdb: FONTS.clone(),
        ..Default::default()
    };
    usvg::Tree::from_data(bytes, &options)
        .map(Arc::new)
        .map_err(|e| e.to_string())
}

/// The SVG drawn at `scale` device pixels per unit, as a BGRA image with straight alpha (what
/// gpui's raster pictures are).
fn draw_svg(tree: &usvg::Tree, scale: f32) -> Option<Arc<RenderImage>> {
    let size = tree.size();
    let width = (size.width() * scale).ceil().clamp(1., MAX_RASTER) as u32;
    let height = (size.height() * scale).ceil().clamp(1., MAX_RASTER) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    let transform = tiny_skia::Transform::from_scale(
        width as f32 / size.width().max(1e-3),
        height as f32 / size.height().max(1e-3),
    );
    resvg::render(tree, transform, &mut pixmap.as_mut());
    let mut data = pixmap.take();
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel =
                    ((*channel as u16 * 255 + alpha as u16 / 2) / alpha as u16).min(255) as u8;
            }
        }
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(width, height, data)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_as_preserves_image_bytes_and_the_original_file() {
        let dir = std::env::temp_dir().join(format!("flux-image-save-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let data = b"\x89PNG\r\n\x1a\n\0\xff";
        let image = ImageSource::Bytes {
            name: "снимок.png".into(),
            media_type: "image/png".into(),
            data: Arc::from(data.as_slice()),
        };
        let original = dir.join(image.name());
        let copy = dir.join("copy.png");
        image.save_to(&original).unwrap();
        let file = ImageSource::File(original.clone());
        file.save_to(&original).unwrap();
        file.save_to(&copy).unwrap();
        assert_eq!(std::fs::read(&original).unwrap(), data);
        assert_eq!(std::fs::read(&copy).unwrap(), data);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pictures_are_told_by_their_extension() {
        for name in [
            "a.png", "b.JPG", "c.jpeg", "d.gif", "e.webp", "f.bmp", "g.ico", "h.svg", "i.tiff",
        ] {
            assert!(is_image(Path::new(name)), "{name}");
        }
        for name in ["a.rs", "b.txt", "c", "png", "d.svgz"] {
            assert!(!is_image(Path::new(name)), "{name}");
        }
        assert!(is_svg(Path::new("icon.SVG")));
        assert!(!is_svg(Path::new("icon.png")));
    }

    #[test]
    fn a_png_is_decoded_to_its_size() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 128]))
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let loaded = read(
            &ImageSource::Bytes {
                name: "x.png".into(),
                media_type: "image/png".into(),
                data: Arc::from(png.as_slice()),
            },
            None,
            None,
        );
        assert_eq!(loaded.format, "PNG");
        let Ok(Decoded::Raster(image, width, height)) = loaded.picture else {
            panic!("not decoded");
        };
        assert_eq!((width, height), (3, 2));
        // BGRA: red is in the third byte.
        assert_eq!(&image.as_bytes(0).unwrap()[..4], &[0, 0, 255, 128]);
    }

    #[test]
    fn a_large_picture_is_kept_at_the_screen_size() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(400, 100, image::Rgba([0, 255, 0, 255]))
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let Ok(Decoded::Raster(image, width, height)) =
            decode_raster(&png, Some(image::ImageFormat::Png), Some((100, 100)))
        else {
            panic!("not decoded");
        };
        assert_eq!((width, height), (400, 100), "its own size");
        assert_eq!(
            (image.size(0).width.0, image.size(0).height.0),
            (100, 25),
            "the pixels kept: fit into the screen"
        );
        assert_eq!(display_size(50, 40, (100, 100)), None, "fits already");
        assert_eq!(display_size(50, 40, (0, 0)), None, "no screen known");
    }

    #[test]
    fn an_svg_is_drawn_at_the_asked_scale() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="5"><rect width="10" height="5" fill="#00f"/></svg>"##;
        let tree = parse_svg(svg).unwrap();
        let image = draw_svg(&tree, 3.).unwrap();
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (30, 15));
        // Blue, opaque, in BGRA.
        assert_eq!(&image.as_bytes(0).unwrap()[..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn a_zoom_step_always_shows() {
        // Fit at 66.9 %: 67 % would look like nothing happened.
        assert_eq!(zoom_step(0.669, true), 0.75);
        assert_eq!(zoom_step(0.75, true), 1.);
        assert_eq!(zoom_step(0.75, false), 0.67);
        assert_eq!(zoom_step(1.02, false), 0.75);
        assert_eq!(zoom_step(MAX_ZOOM, true), MAX_ZOOM);
        assert_eq!(zoom_step(MIN_ZOOM, false), MIN_ZOOM);
    }

    #[test]
    fn a_pinch_zooms_by_its_magnification_within_the_limits() {
        assert_eq!(pinch_zoom(1., 0.5), 1.5);
        assert_eq!(pinch_zoom(2., -0.25), 1.5);
        assert_eq!(pinch_zoom(MAX_ZOOM * 0.9, 0.5), MAX_ZOOM);
        assert_eq!(pinch_zoom(MIN_ZOOM * 1.1, -0.5), MIN_ZOOM);
        assert_eq!(pinch_zoom(1., -3.), MIN_ZOOM);
    }

    #[test]
    fn the_wheel_zooms_as_little_as_it_moves() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // A mouse's line: about 10 %.
        assert!(close(wheel_zoom(1., 20.), 0.1f32.exp()));
        // A touchpad pinch's small step on Windows (Ctrl with a tenth of a line): about 1 %.
        let small = wheel_zoom(1., 2.);
        assert!(small > 1. && small < 1.011, "{small}");
        // Split finely or not, the same way zooms the same, and back to where it started.
        let fine = (0..30).fold(1., |scale, _| wheel_zoom(scale, 2.));
        assert!(close(fine, wheel_zoom(1., 60.)), "{fine}");
        assert!(close(wheel_zoom(fine, -60.), 1.));
        assert_eq!(wheel_zoom(MAX_ZOOM, 60.), MAX_ZOOM);
        assert_eq!(wheel_zoom(MIN_ZOOM, -60.), MIN_ZOOM);
    }

    #[test]
    fn the_point_under_the_fingers_stays_there() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let span = Span {
            natural: 1000.,
            viewport: 800.,
            padding: PADDING,
        };
        // A picture larger than the view, scrolled; the pinch a third of the way in.
        let (anchor, offset) = (300., -100.);
        let spot = span.point_at(anchor, offset, 1.);
        for scale in [0.9, 1.1, 2., 5.] {
            let moved = span.offset_for(spot, anchor, scale);
            assert!(close(span.point_at(anchor, moved, scale), spot), "{scale}");
        }
        // A picture in the middle of the view, with room beside it: the first steps of a pinch
        // can't move it (it doesn't scroll past its start); as it grows, the spot the pinch began
        // on comes back under the fingers.
        let small = Span {
            natural: 700.,
            ..span
        };
        let spot = small.point_at(200., 0., 1.);
        assert!(close(spot, 150.));
        let (mut scale, mut offset) = (1., 0.);
        for step in 0..8 {
            scale = pinch_zoom(scale, 0.05);
            offset = small.offset_for(spot, 200., scale);
            if step == 0 {
                assert_eq!(offset, 0.);
            }
        }
        assert!(offset < 0.);
        assert!(close(small.point_at(200., offset, scale), spot));
    }

    #[test]
    fn a_zoomed_picture_stays_within_its_content() {
        let span = Span {
            natural: 1000.,
            viewport: 800.,
            padding: PADDING,
        };
        let zoomed = |anchor: f32, offset: f32, scale: f32| {
            span.offset_for(span.point_at(anchor, offset, 1.), anchor, scale)
        };
        // Zooming out at the left with the picture scrolled to its end: its end stays at the
        // view's end, not past it.
        let end = |scale: f32| 800. - span.content(scale).0;
        assert_eq!(zoomed(10., end(1.), 0.9), end(0.9));
        // At the right with the picture scrolled to its start: its start stays at the view's.
        assert_eq!(zoomed(700., 0., 0.9), 0.);
        // A picture smaller than the view isn't scrolled: it stays in the middle.
        assert_eq!(span.content(0.5), (800., 150.));
        assert_eq!(zoomed(700., -200., 0.5), 0.);
    }

    #[test]
    fn sizes_read_short() {
        assert_eq!(format_size(830), "830 B");
        assert_eq!(format_size(12 * 1024), "12 KB");
        assert_eq!(format_size(3 * 1024 * 1024 / 2), "1.5 MB");
    }
}
