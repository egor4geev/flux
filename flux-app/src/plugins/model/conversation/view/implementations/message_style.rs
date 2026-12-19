use std::path::Path;

use flux_plugin::api::ui::ConversationSpec;

use crate::base::prompt_input;
use crate::plugins::model::conversation::markup;

/// The files the field shows as pictures: a chip with a thumbnail.
const PICTURE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

/// The field's styling: its Markdown as it is typed when the field has formatting (part 5).
pub(in crate::plugins) fn styling(spec: &ConversationSpec) -> Option<prompt_input::Styling> {
    spec.composer
        .as_ref()
        .is_some_and(|composer| composer.formatting)
        .then_some(markup::markup as prompt_input::Styling)
}

/// A file the field shows as a picture (its chip has a thumbnail): PNG, JPEG, WebP, GIF.
pub(in crate::plugins) fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            PICTURE_EXTENSIONS
                .iter()
                .any(|picture| extension.eq_ignore_ascii_case(picture))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_uses_picture_extensions_and_opt_in_markdown() {
        use flux_plugin::api::ui::ComposerSpec;
        assert!(is_picture(Path::new("photo.JpEg")));
        assert!(!is_picture(Path::new("photo.jpeg.txt")));
        let mut spec = ConversationSpec {
            composer: None,
            empty_text: None,
            message_actions: vec![],
            field_button: None,
            selection_actions: vec![],
            field_note: None,
            own_links: false,
            reactions: vec![],
        };
        assert!(styling(&spec).is_none());
        spec.composer = Some(ComposerSpec {
            placeholder: String::new(),
            attachments: false,
            actions: vec![],
            formatting: true,
            panel: vec![],
            triggers: vec![],
            send_options: vec![],
        });
        assert!(styling(&spec).is_some());
    }
}
