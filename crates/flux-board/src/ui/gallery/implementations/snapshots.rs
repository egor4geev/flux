//! Lazy background decoding and bounded LRU GPU atlas cache for board snapshots.

use std::sync::Arc;

use gpui::{App, Context, RenderImage};

use crate::api::gallery::{BoardSnapshotLoader, SnapshotBytes, SnapshotRequest};
use crate::ui::gallery::enums::snapshot_entry::SnapshotEntry;
use crate::ui::gallery::structs::board_gallery::BoardGallery;
use crate::ui::gallery::structs::snapshot_cache::SnapshotCache;
use crate::ui::gallery::structs::snapshot_cache_key::SnapshotCacheKey;

/// Maximum decoded snapshots kept in VRAM at once (prevents atlas bloat with 200+ boards).
const MAX_CACHED_IMAGES: usize = 64;
/// Maximum concurrent background decode jobs while scrolling fast.
const MAX_IN_FLIGHT: usize = 4;
/// Maximum side length in pixels for card/list thumbnails vs inline viewer previews.
const THUMB_MAX_SIDE: u32 = 640;
const VIEWER_MAX_SIDE: u32 = 1600;

impl SnapshotCache {
    /// Rotates the active visible key set at the start of a new gallery render pass so keys touched
    /// during either the current or immediately preceding pass remain pinned against LRU eviction.
    pub(in crate::ui::gallery) fn begin_render_pass(&mut self) {
        std::mem::swap(&mut self.prev_active_keys, &mut self.active_keys);
        self.active_keys.clear();
    }

    fn touch_lru(&mut self, key: &SnapshotCacheKey) {
        if self.lru.back() != Some(key) {
            self.lru.retain(|k| k != key);
            self.lru.push_back(key.clone());
        }
    }

    fn is_pinned(&self, key: &SnapshotCacheKey) -> bool {
        self.active_keys.contains(key) || self.prev_active_keys.contains(key)
    }

    /// Returns the best already-decoded image for `(snapshot_key, dark_theme)` without queuing I/O.
    /// The boolean is `true` when the returned image is already high-resolution.
    pub(in crate::ui::gallery) fn peek_decoded(
        &self,
        snapshot_key: &str,
        dark_theme: bool,
    ) -> (Option<Arc<RenderImage>>, bool) {
        for high_res in [true, false] {
            let key = SnapshotCacheKey {
                snapshot_key: snapshot_key.to_string(),
                dark_theme,
                high_res,
            };
            if let Some(SnapshotEntry::Ready(img)) = self.entries.get(&key) {
                return (Some(img.clone()), high_res);
            }
        }
        (None, false)
    }

    /// Returns the cached image if ready, or queues a lazy background load if not yet fetched.
    pub(in crate::ui::gallery) fn get_or_queue(
        &mut self,
        board_id: &str,
        snapshot_key: &str,
        dark_theme: bool,
        high_res: bool,
    ) -> Option<Arc<RenderImage>> {
        let key = SnapshotCacheKey {
            snapshot_key: snapshot_key.to_string(),
            dark_theme,
            high_res,
        };
        self.active_keys.insert(key.clone());
        if let Some(entry) = self.entries.get(&key) {
            let result = match entry {
                SnapshotEntry::Ready(image) => Some(image.clone()),
                SnapshotEntry::Missing => None,
            };
            self.touch_lru(&key);
            return result;
        }
        // Fallback to a low-res thumbnail while high-res viewer image is decoding.
        let fallback = if high_res {
            let low = SnapshotCacheKey {
                snapshot_key: snapshot_key.to_string(),
                dark_theme,
                high_res: false,
            };
            self.active_keys.insert(low.clone());
            match self.entries.get(&low) {
                Some(SnapshotEntry::Ready(image)) => {
                    let img = image.clone();
                    self.touch_lru(&low);
                    Some(img)
                }
                _ => None,
            }
        } else {
            None
        };
        if !self.in_flight.contains(&key) && !self.pending.iter().any(|(k, _)| k == &key) {
            let req = SnapshotRequest {
                board_id: board_id.to_string(),
                snapshot_key: snapshot_key.to_string(),
                dark_theme,
            };
            // Viewer requests jump to the front of the queue so previews appear immediately.
            if high_res {
                self.pending.push_front((key, req));
            } else {
                self.pending.push_back((key, req));
            }
        }
        fallback
    }

    /// Inserts a decoded snapshot (or `Missing` sentinel) and evicts only non-visible oldest images
    /// when over capacity (never evicting cards visible in the active render pass).
    pub(in crate::ui::gallery) fn finish(
        &mut self,
        key: SnapshotCacheKey,
        image: Option<Arc<RenderImage>>,
        cx: &mut App,
    ) {
        self.finish_with_drop(key, image, |img| cx.drop_image(img, None));
    }

    pub(in crate::ui::gallery) fn finish_with_drop(
        &mut self,
        key: SnapshotCacheKey,
        image: Option<Arc<RenderImage>>,
        mut drop_img: impl FnMut(Arc<RenderImage>),
    ) {
        self.in_flight.remove(&key);
        let entry = match image {
            Some(img) => SnapshotEntry::Ready(img),
            None => SnapshotEntry::Missing,
        };
        self.entries.insert(key.clone(), entry);
        self.touch_lru(&key);
        while self.lru.len() > MAX_CACHED_IMAGES {
            let Some(evict_pos) = self
                .lru
                .iter()
                .position(|candidate| candidate != &key && !self.is_pinned(candidate))
            else {
                // Every cached entry is currently visible on screen; keep them to prevent thrashing.
                break;
            };
            if let Some(oldest) = self.lru.remove(evict_pos)
                && let Some(SnapshotEntry::Ready(img)) = self.entries.remove(&oldest)
            {
                drop_img(img);
            }
        }
    }

    /// Releases every decoded GPU atlas image when the gallery view is dropped.
    pub(in crate::ui::gallery) fn release_all(&mut self, cx: &mut App) {
        self.pending.clear();
        self.in_flight.clear();
        self.lru.clear();
        self.active_keys.clear();
        self.prev_active_keys.clear();
        for (_, entry) in self.entries.drain() {
            if let Some(img) = match entry {
                SnapshotEntry::Ready(img) => Some(img),
                SnapshotEntry::Missing => None,
            } {
                cx.drop_image(img, None);
            }
        }
    }
}

impl BoardGallery {
    /// Spawns background decode jobs for queued visible snapshots up to `MAX_IN_FLIGHT`.
    pub(in crate::ui::gallery) fn pump_snapshot_loads(&mut self, cx: &mut Context<Self>) {
        let Some(loader) = self.loader.clone() else {
            self.snapshots.pending.clear();
            return;
        };
        while self.snapshots.in_flight.len() < MAX_IN_FLIGHT {
            let Some((key, request)) = self.snapshots.pending.pop_front() else {
                break;
            };
            if self.snapshots.entries.contains_key(&key)
                || !self.snapshots.in_flight.insert(key.clone())
            {
                continue;
            }
            let max_side = if key.high_res {
                VIEWER_MAX_SIDE
            } else {
                THUMB_MAX_SIDE
            };
            let loader = loader.clone();
            let task = cx.spawn(async move |this, cx| {
                let decoded = cx
                    .background_executor()
                    .spawn(async move { load_and_decode(&loader, &request, max_side) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.snapshots.finish(key, decoded, cx);
                    this.pump_snapshot_loads(cx);
                    cx.notify();
                });
            });
            self._decode_tasks.push(task);
            if self._decode_tasks.len() > MAX_IN_FLIGHT * 4 {
                self._decode_tasks.drain(..MAX_IN_FLIGHT * 2);
            }
        }
    }
}

pub(in crate::ui::gallery) fn snapshot_for_fields(
    loader: &Option<Arc<dyn BoardSnapshotLoader>>,
    snapshots: &mut SnapshotCache,
    board_id: &str,
    snapshot_key: Option<&str>,
    dark_theme: bool,
    high_res: bool,
) -> Option<Arc<RenderImage>> {
    let key = snapshot_key?;
    loader.as_ref()?;
    snapshots.get_or_queue(board_id, key, dark_theme, high_res)
}

fn load_and_decode(
    loader: &Arc<dyn BoardSnapshotLoader>,
    request: &SnapshotRequest,
    max_side: u32,
) -> Option<Arc<RenderImage>> {
    let SnapshotBytes { bytes, media_type } = loader.load(request)?;
    decode_snapshot_bytes(&bytes, &media_type, max_side)
}

/// Decodes encoded image bytes into a downscaled BGRA [`RenderImage`]. Never panics on bad input.
pub(crate) fn decode_snapshot_bytes(
    bytes: &[u8],
    media_type: &str,
    max_side: u32,
) -> Option<Arc<RenderImage>> {
    if bytes.is_empty() {
        return None;
    }
    let format = match media_type.trim().to_ascii_lowercase().as_str() {
        "image/png" => Some(image::ImageFormat::Png),
        "image/jpeg" | "image/jpg" => Some(image::ImageFormat::Jpeg),
        "image/webp" => Some(image::ImageFormat::WebP),
        _ => None,
    };
    let decoded = match format {
        Some(fmt) => image::load_from_memory_with_format(bytes, fmt)
            .or_else(|_| image::load_from_memory(bytes)),
        None => image::load_from_memory(bytes),
    }
    .ok()?;
    let (width, height) = (decoded.width().max(1), decoded.height().max(1));
    let scaled = if width.max(height) > max_side {
        decoded.resize(max_side, max_side, image::imageops::FilterType::Triangle)
    } else {
        decoded
    };
    let mut rgba = scaled.into_rgba8();
    // gpui expects BGRA channel order in RenderImage frames.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_snapshot_bytes_scales_valid_png_and_rejects_corrupt_data() {
        let mut rgba = image::RgbaImage::new(80, 40);
        for pixel in rgba.pixels_mut() {
            *pixel = image::Rgba([20, 120, 240, 255]);
        }
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(rgba)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();

        let rendered = decode_snapshot_bytes(&png, "image/png", 40).expect("valid png");
        let size = rendered.size(0);
        assert_eq!((size.width.0, size.height.0), (40, 20));
        assert!(decode_snapshot_bytes(b"corrupt", "image/png", 40).is_none());
        assert!(decode_snapshot_bytes(b"", "image/png", 40).is_none());
    }

    fn dummy_image() -> Arc<RenderImage> {
        let rgba = image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255]));
        Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]))
    }

    #[test]
    fn visible_snapshots_above_cap_never_evict_and_offscreen_ones_do() {
        let mut cache = SnapshotCache::default();
        let visible_count = MAX_CACHED_IMAGES + 20;
        let mut dropped = 0usize;

        cache.begin_render_pass();
        for i in 0..visible_count {
            let key_str = format!("snap-{i}");
            assert!(
                cache
                    .get_or_queue(&format!("b-{i}"), &key_str, false, false)
                    .is_none()
            );
            let key = SnapshotCacheKey {
                snapshot_key: key_str,
                dark_theme: false,
                high_res: false,
            };
            cache.finish_with_drop(key, Some(dummy_image()), |_| dropped += 1);
        }
        assert_eq!(cache.entries.len(), visible_count);
        assert_eq!(dropped, 0);

        // Next frame still shows all `visible_count` cards: zero re-queues, all hits.
        cache.begin_render_pass();
        cache.pending.clear();
        for i in 0..visible_count {
            assert!(
                cache
                    .get_or_queue(&format!("b-{i}"), &format!("snap-{i}"), false, false)
                    .is_some()
            );
        }
        assert!(cache.pending.is_empty());

        // Scroll away so only 16 cards are visible for two passes: off-screen entries evict to cap.
        for _ in 0..2 {
            cache.begin_render_pass();
            for i in 0..16 {
                assert!(
                    cache
                        .get_or_queue(&format!("b-{i}"), &format!("snap-{i}"), false, false)
                        .is_some()
                );
            }
        }
        let extra = SnapshotCacheKey {
            snapshot_key: "snap-extra".into(),
            dark_theme: false,
            high_res: false,
        };
        cache.finish_with_drop(extra, Some(dummy_image()), |_| dropped += 1);
        assert_eq!(cache.entries.len(), MAX_CACHED_IMAGES);
        assert!(dropped >= 20);
        for i in 0..16 {
            let key = SnapshotCacheKey {
                snapshot_key: format!("snap-{i}"),
                dark_theme: false,
                high_res: false,
            };
            assert!(cache.entries.contains_key(&key));
        }
    }

    #[test]
    fn cache_hit_promotes_entry_to_mru() {
        let mut cache = SnapshotCache::default();
        for i in 0..=MAX_CACHED_IMAGES {
            let key = SnapshotCacheKey {
                snapshot_key: format!("k-{i}"),
                dark_theme: false,
                high_res: false,
            };
            cache.finish_with_drop(key, Some(dummy_image()), |_| {});
            if i == MAX_CACHED_IMAGES - 1 {
                // Touch k-0 before inserting the 65th item so k-1 becomes the oldest instead.
                assert!(cache.get_or_queue("b-0", "k-0", false, false).is_some());
                cache.active_keys.clear();
            }
        }
        let k0 = SnapshotCacheKey {
            snapshot_key: "k-0".into(),
            dark_theme: false,
            high_res: false,
        };
        let k1 = SnapshotCacheKey {
            snapshot_key: "k-1".into(),
            dark_theme: false,
            high_res: false,
        };
        assert!(cache.entries.contains_key(&k0));
        assert!(!cache.entries.contains_key(&k1));
    }
}
