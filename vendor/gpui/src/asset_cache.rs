use crate::{App, RenderImage, SharedString, SharedUri};
use futures::{Future, TryFutureExt};

use std::fmt::Debug;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// An enum representing
#[derive(Debug, PartialEq, Eq, Hash, Clone)]
pub enum Resource {
    /// This resource is at a given URI
    Uri(SharedUri),
    /// This resource is at a given path in the file system
    Path(Arc<Path>),
    /// This resource is embedded in the application binary
    Embedded(SharedString),
}

impl From<SharedUri> for Resource {
    fn from(value: SharedUri) -> Self {
        Self::Uri(value)
    }
}

impl From<PathBuf> for Resource {
    fn from(value: PathBuf) -> Self {
        Self::Path(value.into())
    }
}

impl From<Arc<Path>> for Resource {
    fn from(value: Arc<Path>) -> Self {
        Self::Path(value)
    }
}

/// A trait for asynchronous asset loading.
pub trait Asset: 'static {
    /// The source of the asset.
    type Source: Clone + Hash + Send;

    /// The loaded asset
    type Output: Clone + Send;

    /// Load the asset asynchronously
    fn load(
        source: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static;

    /// Flux patch: a decoded picture (`img`'s loaders): the asset cache lets it go once no window
    /// has drawn it for [`crate::IMAGE_ASSET_IDLE`], and counts it ([`App::image_asset_memory`]).
    const IMAGE: bool = false;

    /// Flux patch: the picture a loaded image asset holds.
    fn render_image(_output: &Self::Output) -> Option<Arc<RenderImage>> {
        None
    }
}

/// An asset Loader which logs the [`Err`] variant of a [`Result`] during loading
pub enum AssetLogger<T> {
    #[doc(hidden)]
    _Phantom(PhantomData<T>, &'static dyn crate::seal::Sealed),
}

impl<T, R, E> Asset for AssetLogger<T>
where
    T: Asset<Output = Result<R, E>>,
    R: Clone + Send,
    E: Clone + Send + std::fmt::Display,
{
    type Source = T::Source;

    type Output = T::Output;

    fn load(
        source: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let load = T::load(source, cx);
        load.inspect_err(|e| log::error!("Failed to load asset: {}", e))
    }

    // Flux patch: the logged loader is a picture when what it logs is.
    const IMAGE: bool = T::IMAGE;

    fn render_image(output: &Self::Output) -> Option<Arc<RenderImage>> {
        T::render_image(output)
    }
}

/// Use a quick, non-cryptographically secure hash function to get an identifier from data
pub fn hash<T: Hash>(data: &T) -> u64 {
    let mut hasher = collections::FxHasher::default();
    data.hash(&mut hasher);
    hasher.finish()
}

// Flux patch: decoded image assets that no window has drawn for a while leave the cache.
//
// gpui 0.2.2 kept every asset `fetch_asset` ever loaded in `App::loading_assets` for good (only
// `remove_asset` drops one), and the pictures' tiles in the windows' sprite atlases with them: a
// Markdown preview's pictures, logos, attachments stayed decoded for the life of the app. Now an
// image asset (`Asset::IMAGE`) remembers when it was last fetched; one that no window drew in its
// last frame and that nothing fetched for `IMAGE_ASSET_IDLE` is removed, its tiles dropped from
// every window's atlas. Drawing it again loads it again. A window draws a picture when an element
// fetches it through `Window::use_asset` / `get_asset` (`Window::image_assets_drawn`); a cached
// view replaying its last frame replays the pictures it drew (`view.rs`).

/// Flux patch: how long a decoded image asset no window shows stays in the cache. Long enough
/// that a preview toggled off and on, or pictures scrolled out and back, don't decode again; short
/// enough that the pictures of a closed preview or chat are gone within the minute.
pub const IMAGE_ASSET_IDLE: std::time::Duration = std::time::Duration::from_secs(30);

/// Flux patch: how often the cache looks for image assets to let go.
const IMAGE_ASSET_SWEEP: std::time::Duration = std::time::Duration::from_secs(10);

/// Flux patch: the decoded image assets held now ([`App::image_asset_memory`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImageAssetMemory {
    /// Pictures decoded (an animation counts once).
    pub images: usize,
    /// Their frames' pixels, four bytes a pixel.
    pub bytes: u64,
}

pub(crate) type AssetId = (std::any::TypeId, u64);

struct ImageAssetUse {
    last_used: std::time::Instant,
    /// The picture of the loaded task (`None` while it loads; `Some(None)`: it failed).
    image: fn(&dyn std::any::Any) -> Option<Option<Arc<RenderImage>>>,
}

/// Flux patch: the image assets' uses (in `App`).
#[derive(Default)]
pub(crate) struct ImageAssets {
    uses: collections::FxHashMap<AssetId, ImageAssetUse>,
    sweeping: bool,
}

fn image_of<A: Asset>(task: &dyn std::any::Any) -> Option<Option<Arc<RenderImage>>> {
    use futures::FutureExt as _;
    let task = task.downcast_ref::<futures::future::Shared<crate::Task<A::Output>>>()?;
    task.clone()
        .now_or_never()
        .map(|output| A::render_image(&output))
}

impl App {
    /// Flux patch: an image asset was fetched (`fetch_asset`): it stays a while longer.
    pub(crate) fn note_image_asset_use<A: Asset>(&mut self, id: AssetId) {
        let now = self.background_executor().now();
        self.image_assets.uses.insert(
            id,
            ImageAssetUse {
                last_used: now,
                image: image_of::<A>,
            },
        );
        if !self.image_assets.sweeping {
            self.image_assets.sweeping = true;
            self.spawn(async move |cx| {
                loop {
                    cx.background_executor().timer(IMAGE_ASSET_SWEEP).await;
                    match cx.update(|cx| cx.sweep_image_assets()) {
                        Ok(true) => {}
                        _ => break,
                    }
                }
            })
            .detach();
        }
    }

    /// Flux patch: drops the decoded image assets no window drew in its last frame and nothing
    /// fetched for [`IMAGE_ASSET_IDLE`], with their atlas tiles. Says whether any is left to watch
    /// (the sweeping stops when none is; the next image asset starts it again). A window out for
    /// an update can't be asked what it shows: nothing goes this time.
    pub(crate) fn sweep_image_assets(&mut self) -> bool {
        let now = self.background_executor().now();
        let mut on_screen = collections::FxHashSet::default();
        for window in self.windows.values() {
            match window {
                Some(window) => on_screen.extend(window.image_assets_on_screen.iter().copied()),
                None => return true,
            }
        }
        let idle: Vec<AssetId> = self
            .image_assets
            .uses
            .iter()
            .filter(|(id, used)| {
                now.saturating_duration_since(used.last_used) >= IMAGE_ASSET_IDLE
                    && !on_screen.contains(*id)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in idle {
            let Some(used) = self.image_assets.uses.remove(&id) else {
                continue;
            };
            let Some(task) = self.loading_assets.remove(&id) else {
                continue;
            };
            match (used.image)(task.as_ref()) {
                Some(Some(image)) => self.drop_image(image, None),
                // A failed load: drawn again, it is tried again.
                Some(None) => {}
                // Still loading: it stays.
                None => {
                    self.loading_assets.insert(id, task);
                    self.image_assets.uses.insert(id, used);
                }
            }
        }
        self.image_assets.sweeping = !self.image_assets.uses.is_empty();
        self.image_assets.sweeping
    }

    /// Flux patch: whether a window drew the entity (a view) in its last frame — a view with a big
    /// picture lets it go once it is out of sight (Flux's picture viewer). The views of the frame,
    /// not the entities it read (a tab bar reads every tab's title each frame); a window out for an
    /// update isn't looked at.
    pub fn entity_drawn(&self, entity: crate::EntityId) -> bool {
        self.windows
            .values()
            .flatten()
            .any(|window| window.rendered_frame.dispatch_tree.contains_view(entity))
    }

    /// Flux patch: what the decoded image assets in the cache take (the memory report).
    pub fn image_asset_memory(&self) -> ImageAssetMemory {
        let mut memory = ImageAssetMemory::default();
        for (id, used) in &self.image_assets.uses {
            let Some(image) = self
                .loading_assets
                .get(id)
                .and_then(|task| (used.image)(task.as_ref()).flatten())
            else {
                continue;
            };
            memory.images += 1;
            memory.bytes += (0..image.frame_count())
                .map(|frame| {
                    let size = image.size(frame);
                    size.width.0.max(0) as u64 * size.height.0.max(0) as u64 * 4
                })
                .sum::<u64>();
        }
        memory
    }
}

impl ImageAssets {
    pub(crate) fn forget(&mut self, id: &AssetId) {
        self.uses.remove(id);
    }
}

#[cfg(test)]
mod image_asset_tests {
    use super::*;
    use crate::{AppContext as _, ParentElement as _, TestAppContext};
    use std::time::Duration;

    enum TestImage {}

    impl Asset for TestImage {
        type Source = u32;
        type Output = Result<Arc<RenderImage>, String>;

        fn load(
            _source: Self::Source,
            _cx: &mut App,
        ) -> impl Future<Output = Self::Output> + Send + 'static {
            async move {
                let buffer = image::RgbaImage::new(2, 2);
                Ok(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
            }
        }

        const IMAGE: bool = true;

        fn render_image(output: &Self::Output) -> Option<Arc<RenderImage>> {
            output.as_ref().ok().cloned()
        }
    }

    #[crate::test]
    fn an_image_asset_nothing_draws_is_let_go(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let _ = cx.fetch_asset::<TestImage>(&1);
        });
        cx.run_until_parked();
        let held = ImageAssetMemory {
            images: 1,
            bytes: 16,
        };
        assert_eq!(cx.update(|cx| cx.image_asset_memory()), held);
        cx.executor().advance_clock(Duration::from_secs(25));
        cx.run_until_parked();
        // Fetched again (drawn) before it was idle long enough: it stays.
        cx.update(|cx| {
            let _ = cx.fetch_asset::<TestImage>(&1);
        });
        cx.executor().advance_clock(Duration::from_secs(25));
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| cx.image_asset_memory()), held);
        cx.executor().advance_clock(Duration::from_secs(20));
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| cx.image_asset_memory()),
            ImageAssetMemory::default()
        );
        assert!(cx.update(|cx| cx.loading_assets.is_empty()));
        // Drawn again: loaded again.
        cx.update(|cx| {
            let _ = cx.fetch_asset::<TestImage>(&1);
        });
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| cx.image_asset_memory()), held);
    }

    struct Tab {
        title: &'static str,
    }

    impl crate::Render for Tab {
        fn render(
            &mut self,
            _: &mut crate::Window,
            _: &mut crate::Context<Self>,
        ) -> impl crate::IntoElement {
            crate::div().child(self.title)
        }
    }

    /// A tab bar: reads every tab's title each frame, draws only the shown tab.
    struct Tabs {
        tab: crate::Entity<Tab>,
        shown: bool,
    }

    impl crate::Render for Tabs {
        fn render(
            &mut self,
            _: &mut crate::Window,
            cx: &mut crate::Context<Self>,
        ) -> impl crate::IntoElement {
            let title = self.tab.read(cx).title;
            crate::div()
                .child(title)
                .children(self.shown.then(|| self.tab.clone()))
        }
    }

    #[crate::test]
    fn a_view_only_read_by_the_frame_is_not_drawn(cx: &mut TestAppContext) {
        let (tabs, cx) = cx.add_window_view(|_, cx| Tabs {
            tab: cx.new(|_| Tab { title: "picture" }),
            shown: false,
        });
        let tab = tabs.read_with(cx, |tabs, _| tabs.tab.entity_id());
        cx.update(|window, cx| {
            window.draw(cx).clear();
        });
        // Asked outside the window's update (as the picture viewer's watch does): a window out for
        // an update isn't looked at.
        assert!(!cx.cx.update(|cx| cx.entity_drawn(tab)));
        tabs.update(cx, |tabs, cx| {
            tabs.shown = true;
            cx.notify();
        });
        cx.update(|window, cx| {
            window.draw(cx).clear();
        });
        assert!(cx.cx.update(|cx| cx.entity_drawn(tab)));
    }
}
