use gpui::{App, KeyBinding, actions};

pub const CONTEXT: &str = "ImageView";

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
