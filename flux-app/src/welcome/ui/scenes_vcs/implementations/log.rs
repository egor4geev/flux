use gpui::prelude::*;
use gpui::{App, Div, FontWeight, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::welcome::ui::scenes::{self, SCENE_TEXT, opaque};
use crate::welcome::ui::scenes_vcs::{LogCommit, LogMessage, branch_label, flat, tag_label};

const LOG_ROW: f32 = 24.;

/// A lane of the log's graph: its distance from the previous one, the first one's from the edge.
const LANE_STEP: f32 = 12.;

const LANE_FIRST: f32 = 12.;

/// The log's commits before the new one: a merge of a theme branch, the branch's commit, older work
/// and the first commit with its tag. `labels`: (name, is a tag); `time`: (today, clock). The new
/// commit pushes the last one out of the island.
const HISTORY: [LogCommit; 5] = [
    LogCommit {
        lane: 0,
        rails: &[0, 1],
        labels: &[("main", false)],
        message: LogMessage::Verbatim("Merge branch 'feature/theme'"),
        time: (true, "12:40"),
    },
    LogCommit {
        lane: 1,
        rails: &[0, 1],
        labels: &[("feature/theme", false)],
        message: LogMessage::Translated("Theme: warmer colors"),
        time: (true, "11:05"),
    },
    LogCommit {
        lane: 0,
        rails: &[0, 1],
        labels: &[],
        message: LogMessage::Translated("Palette: shades"),
        time: (false, "18:20"),
    },
    LogCommit {
        lane: 0,
        rails: &[0],
        labels: &[],
        message: LogMessage::Translated("Tests for from_hex"),
        time: (false, "16:02"),
    },
    LogCommit {
        lane: 0,
        rails: &[0],
        labels: &[("v0.1", true)],
        message: LogMessage::Translated("First commit"),
        time: (false, "10:12"),
    },
];

/// The commit the show makes.
const NEW_COMMIT: LogCommit = LogCommit {
    lane: 0,
    rails: &[0],
    labels: &[("main", false)],
    message: LogMessage::Translated("Short #rgb form in from_hex"),
    time: (true, "14:55"),
};

/// The log: its header, then the commits with the graph; `committed` brings the new commit in at
/// the top (the branch's label moves to it).
pub(in crate::welcome::ui::scenes_vcs) fn log_island(committed: f32, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let keys = ui::shortcut_for(&crate::git::ToggleGitWindow, cx);
    let header = div()
        .h(px(26.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon(IconName::GitLog, ui.text_muted).size(px(13.)))
        .child(tr("Log"))
        .child(div().flex_1())
        .children(keys.map(|keys| ui::keys(&keys, ui)));
    let moved = committed > 0.5;
    let new_row = (committed > 0.01).then(|| {
        log_row(&NEW_COMMIT, true, ui)
            .h(px(LOG_ROW * committed))
            .opacity(committed)
            .bg(UiColors::tint(ui.accent, 0.1 * committed))
    });
    let rows = HISTORY.iter().enumerate().map(|(index, commit)| {
        // The branch's label leaves the merge once the new commit holds it.
        let labels = index == 0 && moved;
        log_row(commit, !labels, ui)
    });
    scenes::island(cx)
        .flex()
        .flex_col()
        .when(flat(cx), |island| {
            island.border_t_1().border_color(ui.island_border)
        })
        .child(header)
        .children(new_row)
        .children(rows)
}

/// A row of the log: the graph's rails and the commit's dot, its labels (`labels` — drawn), message
/// and time.
fn log_row(commit: &LogCommit, labels: bool, ui: UiColors) -> Div {
    let lane_x = |lane: usize| LANE_FIRST + lane as f32 * LANE_STEP;
    let lanes = ui.graph_lanes;
    let rails = commit.rails.iter().map(|lane| {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(lane_x(*lane) - 1.))
            .w(px(2.))
            .bg(UiColors::tint(lanes[*lane % lanes.len()], 0.6))
    });
    let dot = div()
        .absolute()
        .top(px(LOG_ROW / 2. - 4.))
        .left(px(lane_x(commit.lane) - 4.))
        .size(px(8.))
        .rounded(px(4.))
        .bg(lanes[commit.lane % lanes.len()])
        .border_1()
        .border_color(opaque(ui.island));
    let message = match commit.message {
        LogMessage::Translated(text) => tr(text).to_string(),
        LogMessage::Verbatim(text) => text.to_string(),
    };
    let (today, clock) = commit.time;
    let time = if today {
        trf("Today {0}", &[&clock])
    } else {
        trf("Yesterday {0}", &[&clock])
    };
    let graph_width = LANE_FIRST * 2. + LANE_STEP;
    div()
        .relative()
        .h(px(LOG_ROW))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .pr(px(10.))
        .overflow_hidden()
        .whitespace_nowrap()
        .child(
            div()
                .relative()
                .w(px(graph_width))
                .h_full()
                .flex_none()
                .children(rails)
                .child(dot),
        )
        .when(labels, |row| {
            row.children(commit.labels.iter().map(|(name, tag)| {
                if *tag {
                    tag_label(name, ui)
                } else {
                    branch_label(name, *name == "main", ui)
                }
            }))
        })
        .child(div().flex_1().min_w_0().overflow_hidden().child(message))
        .child(
            div()
                .flex_none()
                .text_size(px(SCENE_TEXT - 1.))
                .text_color(ui.dim)
                .child(time),
        )
}
