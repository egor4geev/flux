//! Whether the long lines of an editor wrap.

use std::path::Path;
use std::time::Instant;

use gpui::{App, Context, Window};

use crate::ui::view::Editor;
use crate::wrap::ToggleSoftWrap;
use flux_base::{motion, settings, theme};

impl Editor {
    /// Whether this editor's long lines wrap (part 10.5): a commit message's always, and the diff's,
    /// which wraps them itself; a pane of the merge tool and read-only text never (their hosts line
    /// them up by lines); otherwise the editor's own choice (⌃⌥W), else Settings → Editor for the
    /// file's name.
    pub fn soft_wrap_wanted(&self, cx: &App) -> bool {
        if self.message.is_some() || self.host_wraps {
            return true;
        }
        if !self.can_toggle_soft_wrap() {
            return false;
        }
        if let Some(on) = self.soft_wrap {
            return on;
        }
        let Some(name) = self
            .document
            .path()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
        else {
            return false;
        };
        cx.try_global::<settings::Settings>().map_or_else(
            || {
                let masks = settings::EditorSettings::default().soft_wrap_files;
                crate::wrap::matches_masks(&masks, name)
            },
            |settings| crate::wrap::matches_masks(&settings.editor.soft_wrap_files, name),
        )
    }

    /// ⌃⌥W applies: not a commit message (it always wraps), not a side of a diff or of the merge
    /// tool, not read-only text.
    pub fn can_toggle_soft_wrap(&self) -> bool {
        self.message.is_none()
            && !self.read_only
            && !self.is_hosted()
            && self.frame_decorations.is_none()
            && self.recorded_changes.is_none()
    }

    /// ⌃⌥W: soft wraps on or off in this editor. The caret's row stays where it is on screen while
    /// the text rewraps around it (a caret out of sight leaves the line at the top where it is), and
    /// the rewrapped text fades in.
    pub(in crate::ui::view) fn toggle_soft_wrap(
        &mut self,
        _: &ToggleSoftWrap,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_toggle_soft_wrap() {
            return;
        }
        self.soft_wrap = Some(!self.soft_wrap_wanted(cx));
        let text = self.document.text();
        let head = self
            .document
            .selection()
            .primary()
            .head
            .min(text.len_chars());
        let on_screen = self.wrap.row_of(text, head) as f32 * theme::line_height() - self.scroll.y;
        let height = self
            .layout
            .as_ref()
            .map_or(0., |layout| f32::from(layout.text_bounds.size.height));
        self.rewrap_caret = (0. ..height).contains(&on_screen).then_some(on_screen);
        self.autoscroll = None;
        self.glide = None;
        self.glide_x = None;
        self.rewrapped = motion::enabled().then(Instant::now);
        cx.notify();
    }
}
