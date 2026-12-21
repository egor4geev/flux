use flux_platform::memory::MemoryKind;
use gpui::{GraphicsMemory, GraphicsPurpose};

use crate::app::services::memory_report::report::GraphicsLine;
use crate::i18n::{tr, trf, trn};
use crate::media::image_memory::ImageCache;

/// "12.3 MB": megabytes as the system's monitor counts them (1 MB = 1024 KB).
pub(in crate::app::services::memory_report) fn megabytes(bytes: u64) -> String {
    trf(
        "{0} MB",
        &[&format!("{:.1}", bytes as f64 / (1024. * 1024.))],
    )
}

/// The name of a part of the memory, as the report shows it.
pub fn kind_name(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::Heap => tr("Heap"),
        MemoryKind::Graphics => tr("Graphics buffers"),
        MemoryKind::GraphicsUnmapped => tr("Graphics in video memory"),
        MemoryKind::Anonymous => tr("Unlabeled memory (plugins, compiled code)"),
        MemoryKind::Stacks => tr("Thread stacks"),
        MemoryKind::Code => tr("Changed pages of code and libraries"),
        MemoryKind::Other => tr("Other"),
    }
}

/// A window's textures by purpose, in a fixed order; those that take no memory (a memoryless
/// multisampled texture) are left out.
pub fn graphics_lines(graphics: &GraphicsMemory) -> Vec<GraphicsLine> {
    const ORDER: [GraphicsPurpose; 6] = [
        GraphicsPurpose::Frame,
        GraphicsPurpose::PathAtlas,
        GraphicsPurpose::PathAtlasMultisample,
        GraphicsPurpose::MonochromeAtlas,
        GraphicsPurpose::PolychromeAtlas,
        GraphicsPurpose::InstanceBuffer,
    ];
    ORDER
        .into_iter()
        .filter_map(|purpose| {
            let textures: Vec<_> = graphics
                .textures
                .iter()
                .filter(|texture| texture.purpose == purpose && texture.bytes > 0)
                .collect();
            let first = textures.first()?;
            let size = textures
                .iter()
                .all(|texture| (texture.width, texture.height) == (first.width, first.height))
                .then_some((first.width, first.height))
                .filter(|&(width, height)| width > 0 && height > 0);
            Some(GraphicsLine {
                purpose,
                textures: textures.len(),
                bytes: textures.iter().map(|texture| texture.bytes).sum(),
                size,
            })
        })
        .collect()
}

/// A cache of decoded pictures, as the report names it.
pub fn image_cache_name(cache: ImageCache) -> &'static str {
    match cache {
        ImageCache::PluginPictures => tr("Plugins' pictures (avatars, photos)"),
        ImageCache::PluginMedia => tr("Media playing (videos, stickers)"),
        ImageCache::ImageViewer => tr("Picture viewer"),
        ImageCache::VideoViewer => tr("Video viewer"),
        ImageCache::Transcripts => tr("Pictures in agents' chats"),
        ImageCache::Interface => tr("Interface pictures (Markdown preview, logos)"),
    }
}

/// What a renderer's texture or buffer is for, as the report names it.
pub fn purpose_name(purpose: GraphicsPurpose) -> &'static str {
    match purpose {
        GraphicsPurpose::Frame => tr("Frames"),
        GraphicsPurpose::PathAtlas => tr("Paths"),
        GraphicsPurpose::PathAtlasMultisample => tr("Paths, multisampled"),
        GraphicsPurpose::MonochromeAtlas => tr("Glyphs and icons"),
        GraphicsPurpose::PolychromeAtlas => tr("Pictures and emoji"),
        GraphicsPurpose::InstanceBuffer => tr("Instance buffers"),
    }
}

/// "3 × 2480×1640" or "2 textures".
pub fn graphics_detail(line: &GraphicsLine) -> String {
    match line.size {
        Some((width, height)) => format!("{} × {width}×{height}", line.textures),
        None => trn(line.textures, "{n} texture", "{n} textures"),
    }
}
