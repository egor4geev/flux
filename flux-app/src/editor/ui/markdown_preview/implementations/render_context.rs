use gpui::{App, ListOffset, Window, px};

use crate::base::links;
use crate::editor::model::markdown_preview::Destination;
use crate::editor::ui::markdown_preview::{COLUMN_MAX_WIDTH, Ctx, INSET_X, Jump, glide};
use crate::workspace::Workspace;

impl Ctx {
    /// The width of the column in the last frame.
    pub(in crate::editor::ui::markdown_preview) fn column(&self) -> f32 {
        (self.width.get() - 2. * INSET_X).clamp(120., COLUMN_MAX_WIDTH)
    }

    /// Follows a link of the document.
    pub(in crate::editor::ui::markdown_preview) fn follow(
        &self,
        destination: &Destination,
        window: &mut Window,
        cx: &mut App,
    ) {
        match destination {
            Destination::Web(url) => links::open_url(url, cx),
            Destination::Anchor(anchor) => {
                if let Some(&index) = self.anchors.get(anchor) {
                    let target = ListOffset {
                        item_ix: index,
                        offset_in_item: px(0.),
                    };
                    match self.editor.upgrade() {
                        Some(editor) => editor.update(cx, |editor, cx| {
                            if let Some(state) = &mut editor.markdown {
                                glide(state, Jump::To(target));
                            }
                            cx.notify();
                        }),
                        None => self.list.scroll_to(target),
                    }
                }
            }
            Destination::File(path, _) => {
                let Some(workspace) = window.root::<Workspace>().flatten() else {
                    return;
                };
                let path = path.clone();
                workspace.update(cx, |workspace, cx| {
                    workspace.open_file(path, true, window, cx)
                });
            }
        }
    }
}
