use gpui::prelude::*;
use gpui::{AnyElement, App, Hsla, IntoElement, div, px};

use crate::base::theme::Theme;
use crate::welcome::ui::scenes::{self, phase};
use crate::welcome::ui::scenes_vcs::{
    COLOR_RS, COMMIT_WIDTH, commit_window, editor_island, gap, linear, log_island,
};

/// The log under the editor: its header and five commits.
const LOG_HEIGHT: f32 = 150.;

// --- Version control ---

/// Version control: before — the changed file in the editor, the log under it; the show — ⌘K opens
/// the commit window, the message is typed, Commit takes the two checked files (the third stays: a
/// commit in parts) and the commit comes up at the top of the log, the branch one ahead.
pub fn git(progress: f32, cx: &App) -> AnyElement {
    let open = phase(progress, 0., 0.26);
    let typed = linear(progress, 0.28, 0.7);
    let pressed = phase(progress, 0.72, 0.8);
    let committed = phase(progress, 0.8, 1.);
    let gap = gap(cx);
    let commit = (open > 0.01).then(|| {
        commit_window(typed, pressed, committed, cx)
            .w(px(COMMIT_WIDTH * open))
            .mr(px(gap * open))
            .opacity(open)
    });
    let marks: Vec<(usize, Hsla)> = {
        let ui = Theme::ui(cx);
        vec![
            (4, ui.diff_modified),
            (5, ui.diff_modified),
            (6, ui.diff_added),
            (7, ui.diff_added),
        ]
    };
    let editor = editor_island(
        COLOR_RS,
        &marks,
        1. - committed,
        Some(6),
        committed < 0.5,
        cx,
    )
    .flex_1()
    .min_h_0();
    let log = log_island(committed, cx).h(px(LOG_HEIGHT)).flex_none();
    let content = div().flex_1().min_w_0().flex().children(commit).child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(gap))
            .child(editor)
            .child(log),
    );
    let branch = if committed > 0.5 { "main ↑1" } else { "main" };
    let launchpad = (open > 0.01).then_some(1);
    scenes::mini_window("palette", branch, launchpad, content, cx).into_any_element()
}
