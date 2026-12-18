use std::path::Path;

use flux_plugin::api::ui::ConversationSpec;
use gpui::Window;

use crate::base::prompt_input;
use crate::plugins::model::conversation::markup;

/// The files the field shows as pictures: a chip with a thumbnail.
const PICTURE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

/// A file the field shows as a picture (its chip has a thumbnail): PNG, JPEG, WebP, GIF.
/// The field's styling: its Markdown as it is typed when the field has formatting (part 5).
pub(in crate::plugins::ui::conversation::view) fn styling(
    spec: &ConversationSpec,
) -> Option<prompt_input::Styling> {
    spec.composer
        .as_ref()
        .is_some_and(|composer| composer.formatting)
        .then_some(markup::markup as prompt_input::Styling)
}

pub(in crate::plugins::ui::conversation::view) fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            PICTURE_EXTENSIONS
                .iter()
                .any(|picture| extension.eq_ignore_ascii_case(picture))
        })
}

/// The window is the one the user works in (a scenario in the background counts as such).
pub(in crate::plugins::ui::conversation) fn window_active(window: &Window) -> bool {
    #[cfg(feature = "scenario")]
    if crate::app::scenario::background() {
        return true;
    }
    window.is_window_active()
}
