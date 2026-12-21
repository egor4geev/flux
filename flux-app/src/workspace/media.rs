//! Wiring of the media viewer popup to the window's modal layer and image tabs.

use gpui::{App, Context, Entity, Window};

use super::Workspace;
use crate::media::api::MediaItem;
use crate::media::image_popup::{self, ImagePopup, ViewerHost};
use crate::media::image_view::ImageSource;

/// Installs the window hooks that `media::image_popup` uses to open over a window or promote a
/// picture into an image tab.
pub(super) fn install_viewer_host(cx: &mut App) {
    image_popup::set_host(ViewerHost::new(show_pictures, show_media, open_in_tab), cx);
}

/// Opens the popup over the window with `pictures`, the `index`th in sight.
pub(super) fn open_image_popup(
    workspace: &mut Workspace,
    pictures: Vec<ImageSource>,
    index: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if pictures.is_empty() {
        return;
    }
    workspace.toggle_viewer(window, cx, |_, cx| ImagePopup::new(pictures, index, cx));
}

fn show_pictures(pictures: Vec<ImageSource>, index: usize, window: &mut Window, cx: &mut App) {
    let Some(workspace) = window.root::<Workspace>().flatten() else {
        return;
    };
    workspace.update(cx, |workspace, cx| {
        open_image_popup(workspace, pictures, index, window, cx)
    });
}

fn show_media(
    items: Vec<MediaItem>,
    index: usize,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<ImagePopup>> {
    let workspace = window.root::<Workspace>().flatten()?;
    if items.is_empty() {
        return None;
    }
    workspace.update(cx, |workspace, cx| {
        workspace.toggle_viewer(window, cx, |_, cx| ImagePopup::with_media(items, index, cx));
        // Over a dialog (a profile's gallery) it is the window above it.
        workspace
            .over_view::<ImagePopup>()
            .or_else(|| workspace.modal_view::<ImagePopup>())
    })
}

fn open_in_tab(source: ImageSource, window: &mut Window, cx: &mut App) {
    let Some(workspace) = window.root::<Workspace>().flatten() else {
        return;
    };
    workspace.update(cx, |workspace, cx| {
        workspace.dismiss_modal(window, cx);
        workspace.open_image(source, true, window, cx);
    });
}
