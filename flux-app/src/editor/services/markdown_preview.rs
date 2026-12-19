//! Pictures measured off the UI thread: their sizes read from their files.

use std::path::Path;

use crate::editor::model::markdown_preview::{Destination, Doc, DocBlock, Kind, resolve};

// --- Images and code off the UI thread ---

/// Reads the size of the document's local pictures from their files (only the headers).
pub(in crate::editor) fn measure_images(doc: &mut Doc, dir: Option<&Path>) {
    fn visit(blocks: &mut [DocBlock], dir: Option<&Path>) {
        for block in blocks {
            match &mut block.kind {
                Kind::Images(images) => {
                    for image in images {
                        if image.size.is_none()
                            && let Some(Destination::File(path, _)) = resolve(&image.src, dir)
                        {
                            image.size = picture_size(&path);
                        }
                    }
                }
                Kind::Quote(blocks) | Kind::Alert { blocks, .. } => visit(blocks, dir),
                _ => {}
            }
        }
    }
    visit(&mut doc.blocks, dir);
}

/// A picture file's size in pixels: a raster's from its header, an SVG's from its `viewBox`.
fn picture_size(path: &Path) -> Option<(f32, f32)> {
    let is_svg = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
    if is_svg {
        let data = std::fs::read(path).ok()?;
        let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
        let size = tree.size();
        return Some((size.width(), size.height()));
    }
    let (width, height) = image::image_dimensions(path).ok()?;
    (width > 0 && height > 0).then_some((width as f32, height as f32))
}
