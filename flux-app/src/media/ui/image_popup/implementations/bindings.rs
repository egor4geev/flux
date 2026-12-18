use gpui::{App, KeyBinding, actions};

#[cfg(feature = "scenario")]
use crate::media::image_view::ImageSource;
use crate::media::image_view::{ZoomIn, ZoomOut};
#[cfg(feature = "scenario")]
use crate::media::ui::image_popup::conversation_picture;

pub const CONTEXT: &str = "ImagePopup";

actions!(
    image_popup,
    [
        /// Esc: closes the popup.
        Dismiss,
        /// ←: the previous picture of the message.
        PreviousPicture,
        /// →: the next one.
        NextPicture,
        /// Space: the video in sight plays or pauses.
        TogglePlay,
    ]
);

/// UI scenarios: the popup with the pictures of `FLUX_SCENARIO_POPUP_IMAGES` (paths joined as in
/// `PATH`), from the one `FLUX_SCENARIO_POPUP_INDEX` says (the first by default), as a chat's
/// pictures come.
#[cfg(feature = "scenario")]
pub mod scenario {
    gpui::actions!(image_popup, [PreviewScenarioImages]);

    pub fn pictures() -> Option<(Vec<super::ImageSource>, usize)> {
        let paths = std::env::var_os("FLUX_SCENARIO_POPUP_IMAGES")?;
        let pictures: Vec<_> = std::env::split_paths(&paths)
            .filter_map(|path| std::fs::read(path).ok())
            .enumerate()
            .map(|(index, data)| super::conversation_picture(index, "image/png", data.into()))
            .collect();
        let index = std::env::var("FLUX_SCENARIO_POPUP_INDEX")
            .ok()
            .and_then(|index| index.parse().ok())
            .unwrap_or(0);
        (!pictures.is_empty()).then_some((pictures, index))
    }
}

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("escape", Dismiss, context),
            KeyBinding::new("left", PreviousPicture, context),
            KeyBinding::new("right", NextPicture, context),
            KeyBinding::new("space", TogglePlay, context),
            // The image tab's zoom keys.
            KeyBinding::new("cmd-=", ZoomIn, context),
            KeyBinding::new("cmd-+", ZoomIn, context),
            KeyBinding::new("cmd-shift-=", ZoomIn, context),
            KeyBinding::new("cmd--", ZoomOut, context),
        ],
    );
}
