use std::path::Path;

use flux_core::Document;
use gpui::SharedString;

use crate::i18n::trf;

/// Larger files are not shown in the preview: reading and parsing them would take a noticeable
/// amount of time.
const MAX_PREVIEW_BYTES: u64 = 2 * 1024 * 1024;

/// Reads a file for the preview (on a background thread); a file that is too large yields a message
/// instead of text.
pub(in crate::search::ui::project_search) fn read_preview(
    path: &Path,
) -> Result<Document, SharedString> {
    let size = std::fs::metadata(path)
        .map_err(|err| SharedString::from(err.to_string()))?
        .len();
    if size > MAX_PREVIEW_BYTES {
        let megabytes = size as f64 / (1024. * 1024.);
        return Err(trf(
            "{0} MB — too large to preview",
            &[&format!("{megabytes:.1}")],
        )
        .into());
    }
    Document::open(path).map_err(|err| err.to_string().into())
}
