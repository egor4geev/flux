use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, EntityId, RenderImage};
use image::{DynamicImage, Frame, RgbaImage};

use crate::media::services::pictures::{Key, Pictures, Slot, decode_file, decode_preview};

/// What the decoded pictures may take, all windows together.
pub(in crate::media::services::pictures) const BUDGET: usize = 128 * 1024 * 1024;

/// A picture drawn this recently is on screen: older ones go first, and it goes only when the
/// screen alone is over the budget.
const IN_SIGHT: Duration = Duration::from_millis(600);

/// Sizes are rounded up to a step of this many device pixels: a column resized pixel by pixel
/// doesn't decode its pictures for every pixel.
pub(in crate::media::services::pictures) const SIZE_STEP: u32 = 64;

/// The largest side of a decoded picture whose shown size isn't known.
const MAX_SIDE: u32 = 2048;

/// A preview's proportions are kept as its box's sides scaled to this longer side.
pub(in crate::media::services::pictures) const ASPECT_BASE: u32 = 256;

/// The bytes the decoded pictures take now (for the measurements and the tests).
#[allow(dead_code)]
pub fn memory(cx: &App) -> usize {
    cx.try_global::<Pictures>()
        .map_or(0, |pictures| pictures.total)
}

/// The decoded pictures, for the memory report.
pub(crate) fn count_images(cx: &App, tally: &mut crate::media::image_memory::Tally) {
    if let Some(pictures) = cx.try_global::<Pictures>() {
        count_pictures(pictures, tally);
    }
}

fn count_pictures(pictures: &Pictures, tally: &mut crate::media::image_memory::Tally) {
    for slot in pictures.slots.values() {
        if let Slot::Ready { image, .. } = slot {
            tally.image(image);
        }
    }
}

/// Whether a plugin may show the picture at `path`: an absolute path without `..` in the plugin's
/// install folder or its data folder, or a file the user handed to the plugin ([`grant`]). Others
/// are refused with a line in the log, once.
pub fn allowed(plugin: &str, path: &Path, cx: &mut App) -> bool {
    let inside = |root: &Path| path.starts_with(root);
    let granted = cx.try_global::<Pictures>().is_some_and(|pictures| {
        pictures
            .granted
            .get(plugin)
            .is_some_and(|files| files.contains(path))
    });
    let ok = path.is_absolute()
        && !path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
        && (granted
            || inside(&flux_plugin::paths::data_dir(plugin))
            || crate::base::icons::plugin_folder(plugin).is_some_and(|folder| inside(&folder)));
    if !ok {
        let pictures = cx.default_global::<Pictures>();
        if pictures.refused.insert(path.to_path_buf()) {
            log::warn!(
                "plugin {plugin}: picture {} is outside its folders, not shown",
                path.display()
            );
        }
    }
    ok
}

/// The user handed the file at `path` to the plugin — picked, dropped or pasted into its
/// conversation's field: the plugin may show it as a picture (a sent message's photo from
/// ~/Downloads), until Flux quits.
pub fn grant(plugin: &str, path: &Path, cx: &mut App) {
    let pictures = cx.default_global::<Pictures>();
    pictures.refused.remove(path);
    pictures
        .granted
        .entry(plugin.to_string())
        .or_default()
        .insert(path.to_path_buf());
}

/// The picture at `path` decoded to fit `width` × `height` device pixels (0 — unknown: up to
/// [`MAX_SIDE`]). `None` while it is decoded — `view` is drawn again when it is ready — or when it
/// can't be read.
pub fn file(
    path: &Path,
    width: u32,
    height: u32,
    view: EntityId,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let (max_width, max_height) = decoded_size(width, height);
    let key = Key::File {
        path: path.to_path_buf(),
        width: max_width,
        height: max_height,
    };
    let path = path.to_path_buf();
    get(key, view, cx, move || {
        decode_file(&path, max_width, max_height)
    })
}

/// The size a picture shown at `width` × `height` device pixels is decoded at: the longer side
/// rounded up to [`SIZE_STEP`] (within twice [`MAX_SIDE`]), the other keeping the proportions —
/// the picture is cut to them. An unknown side (0) is [`MAX_SIDE`].
fn decoded_size(width: u32, height: u32) -> (u32, u32) {
    let (width, height) = match (width, height) {
        (0, 0) => (MAX_SIDE, MAX_SIDE),
        (0, height) => (MAX_SIDE, height),
        (width, 0) => (width, MAX_SIDE),
        sides => sides,
    };
    let longer = width.max(height);
    let stepped = (longer.div_ceil(SIZE_STEP) * SIZE_STEP).min(MAX_SIDE * 2);
    let scale = |side: u32| ((side as f64 * stepped as f64 / longer as f64).round() as u32).max(1);
    (scale(width), scale(height))
}

/// A message's preview (`image-spec.preview`: a tiny JPEG) for a box of `width` × `height`
/// (any unit: only the proportions count), enlarged and blurred; `None` while it is decoded or
/// when the bytes aren't a picture.
pub fn preview(
    bytes: &[u8],
    width: f32,
    height: f32,
    view: EntityId,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    let (aspect_width, aspect_height) = aspect(width, height);
    let bytes = bytes.to_vec();
    get(
        Key::Preview(hasher.finish(), aspect_width, aspect_height),
        view,
        cx,
        move || decode_preview(&bytes, aspect_width, aspect_height),
    )
}

/// A box's proportions as whole sides, the longer one [`ASPECT_BASE`].
fn aspect(width: f32, height: f32) -> (u32, u32) {
    if !(width > 0. && height > 0.) {
        return (ASPECT_BASE, ASPECT_BASE);
    }
    let longer = width.max(height);
    let side = |side: f32| ((side / longer * ASPECT_BASE as f32).round() as u32).max(1);
    (side(width), side(height))
}

/// The middle of a picture with the proportions `width` : `height` (all of it when they match).
pub(in crate::media::services::pictures) fn cut_to(
    image: DynamicImage,
    width: u32,
    height: u32,
) -> DynamicImage {
    let (have_width, have_height) = (image.width().max(1), image.height().max(1));
    let (width, height) = (width.max(1) as u64, height.max(1) as u64);
    // The widest part of the proportions that fits, then the tallest.
    let mut cut_width = have_width as u64;
    let mut cut_height = (cut_width * height).div_ceil(width);
    if cut_height > have_height as u64 {
        cut_height = have_height as u64;
        cut_width = ((cut_height * width).div_ceil(height)).min(have_width as u64);
    }
    let (cut_width, cut_height) = (cut_width.max(1) as u32, cut_height.max(1) as u32);
    if (cut_width, cut_height) == (have_width, have_height) {
        return image;
    }
    image.crop_imm(
        (have_width - cut_width) / 2,
        (have_height - cut_height) / 2,
        cut_width,
        cut_height,
    )
}

fn get(
    key: Key,
    view: EntityId,
    cx: &mut App,
    decode: impl FnOnce() -> Option<RgbaImage> + Send + 'static,
) -> Option<Arc<RenderImage>> {
    let pictures = cx.default_global::<Pictures>();
    match pictures.slots.get_mut(&key) {
        Some(Slot::Ready {
            image, used, views, ..
        }) => {
            *used = Instant::now();
            views.insert(view);
            return Some(image.clone());
        }
        Some(Slot::Loading(views)) => {
            views.insert(view);
            return None;
        }
        Some(Slot::Failed) => return None,
        None => {}
    }
    pictures
        .slots
        .insert(key.clone(), Slot::Loading(HashSet::from([view])));
    let task = cx.background_executor().spawn(async move { decode() });
    cx.spawn(async move |cx| {
        let decoded = task.await;
        cx.update(|cx| ready(key, decoded, cx)).ok();
    })
    .detach();
    None
}

/// A picture is decoded: it takes its place, the views that asked are drawn again, and the least
/// recently drawn pictures go while the budget is exceeded.
fn ready(key: Key, decoded: Option<RgbaImage>, cx: &mut App) {
    let mut views = {
        let pictures = cx.default_global::<Pictures>();
        let views = match pictures.slots.remove(&key) {
            Some(Slot::Loading(views)) => views,
            _ => HashSet::new(),
        };
        let slot = match decoded {
            Some(buffer) => {
                let bytes = buffer.as_raw().len();
                pictures.total += bytes;
                Slot::Ready {
                    image: Arc::new(RenderImage::new([Frame::new(buffer)])),
                    bytes,
                    used: Instant::now(),
                    views: views.clone(),
                }
            }
            None => Slot::Failed,
        };
        pictures.slots.insert(key, slot);
        views
    };
    for (image, drew) in evict(cx.default_global::<Pictures>(), Instant::now()) {
        cx.drop_image(image, None);
        views.extend(drew);
    }
    for view in views {
        cx.notify(view);
    }
}

/// Takes the least recently drawn pictures out while the total is over the budget — those on
/// screen only when the screen alone is over it — and returns them for the atlases to let go,
/// with the views that drew them.
fn evict(pictures: &mut Pictures, now: Instant) -> Vec<(Arc<RenderImage>, HashSet<EntityId>)> {
    if pictures.total <= BUDGET {
        return Vec::new();
    }
    let mut ready: Vec<(Instant, Key)> = pictures
        .slots
        .iter()
        .filter_map(|(key, slot)| match slot {
            Slot::Ready { used, .. } => Some((*used, key.clone())),
            _ => None,
        })
        .collect();
    ready.sort_by_key(|(used, _)| *used);
    let mut gone = Vec::new();
    for (used, key) in ready {
        if pictures.total <= BUDGET {
            break;
        }
        // What is on screen stays unless the screen alone is over twice the budget.
        if now.duration_since(used) < IN_SIGHT && pictures.total <= BUDGET * 2 {
            break;
        }
        if let Some(Slot::Ready {
            image,
            bytes,
            views,
            ..
        }) = pictures.slots.remove(&key)
        {
            pictures.total -= bytes;
            gone.push((image, views));
        }
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn picture(pictures: &mut Pictures, name: &str, bytes: usize, used: Instant) {
        let buffer = RgbaImage::new(1, 1);
        pictures.total += bytes;
        pictures.slots.insert(
            Key::File {
                path: PathBuf::from(name),
                width: 64,
                height: 64,
            },
            Slot::Ready {
                image: Arc::new(RenderImage::new([Frame::new(buffer)])),
                bytes,
                used,
                views: HashSet::new(),
            },
        );
    }

    #[test]
    fn the_least_recently_drawn_go_first_and_the_screen_stays() {
        let now = Instant::now();
        let long_ago = now - Duration::from_secs(10);
        let mut pictures = Pictures::default();
        picture(&mut pictures, "old", BUDGET / 2, long_ago);
        picture(
            &mut pictures,
            "older",
            BUDGET / 2,
            long_ago - Duration::from_secs(1),
        );
        picture(&mut pictures, "seen", BUDGET / 2, now);
        let gone = evict(&mut pictures, now);
        assert_eq!(gone.len(), 1);
        assert_eq!(pictures.total, BUDGET);
        assert!(!pictures.slots.contains_key(&Key::File {
            path: PathBuf::from("older"),
            width: 64,
            height: 64,
        }));
        // Only pictures on screen: they stay up to twice the budget.
        let mut pictures = Pictures::default();
        picture(&mut pictures, "a", BUDGET, now);
        picture(&mut pictures, "b", BUDGET / 2, now);
        assert!(evict(&mut pictures, now).is_empty());
    }

    #[test]
    fn the_ready_pictures_are_counted() {
        let mut pictures = Pictures::default();
        picture(&mut pictures, "a", 4, Instant::now());
        picture(&mut pictures, "b", 4, Instant::now());
        pictures.slots.insert(Key::Preview(1, 4, 3), Slot::Failed);
        pictures
            .slots
            .insert(Key::Preview(2, 4, 3), Slot::Loading(HashSet::new()));
        let mut tally = crate::media::image_memory::Tally::default();
        count_pictures(&pictures, &mut tally);
        let facts = tally
            .facts(crate::media::image_memory::ImageCache::PluginPictures)
            .unwrap();
        // Two pictures of 1×1 pixel.
        assert_eq!((facts.images, facts.bytes), (2, 8));
    }

    #[test]
    fn a_picture_is_cut_to_its_boxs_proportions() {
        // The longer side steps up, the other keeps the box's proportions.
        assert_eq!(decoded_size(400, 300), (448, 336));
        assert_eq!(decoded_size(68, 68), (128, 128));
        assert_eq!(decoded_size(0, 0), (MAX_SIDE, MAX_SIDE));
        // A wide picture in a square box (a round video, an album's square): its middle.
        let wide = DynamicImage::new_rgba8(300, 100);
        let cut = cut_to(wide, 128, 128);
        assert_eq!((cut.width(), cut.height()), (100, 100));
        let tall = DynamicImage::new_rgba8(90, 400);
        let cut = cut_to(tall, 4, 3);
        assert_eq!((cut.width(), cut.height()), (90, 68));
        let same = DynamicImage::new_rgba8(40, 30);
        let cut = cut_to(same, 448, 336);
        assert_eq!((cut.width(), cut.height()), (40, 30));
        assert_eq!(aspect(200., 100.), (256, 128));
    }
}
