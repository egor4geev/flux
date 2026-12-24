//! The box with the files: what each side did to them, and the buttons that resolve the selected ones.

use flux_editor::merge_view::{side_labels, side_names};
use flux_git::{ConflictSide, RepoState};
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window, div, px,
};

use crate::Change;
use crate::model::conflicts::{Row, accept_labels, next_step, side_changes, whole_note};
use crate::ui::conflicts::{AcceptLeftColumn, AcceptRightColumn, ConflictsDialog, MergeSelected};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::theme::{Theme, UiColors};

const MIN_HEIGHT: f32 = 190.;

/// More files than this scroll.
const MAX_HEIGHT: f32 = 360.;

const HEAD: f32 = 42.;

const ROW: f32 = 30.;

/// The buttons beside the table.
const BUTTONS: f32 = 172.;

/// The name's column is this much wider than a side's.
const NAME_SHARE: f32 = 1.6;

/// A row of the table: the name, and a cell for each side.
fn cells(name: impl IntoElement, sides: [Div; 2]) -> Div {
    let cell = |share: f32| {
        let mut cell = div().min_w_0().flex_basis(px(0.)).overflow_hidden();
        cell.style().flex_grow = Some(share);
        cell
    };
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(cell(NAME_SHARE).child(name))
        .children(sides.map(|side| cell(1.).child(side)))
}

impl ConflictsDialog {
    pub(in crate::ui::conflicts) fn render_box(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let frame = div()
            .w_full()
            .min_h(px(MIN_HEIGHT))
            .max_h(px(MAX_HEIGHT))
            .flex()
            .rounded(px(11.))
            .border_1()
            .border_color(ui.divider)
            .overflow_hidden();
        if self.rows.is_empty() {
            let (_, state) = self.at_work(cx);
            let done = ui::empty_state(
                IconName::CheckCircle,
                tr("All conflicts are resolved"),
                next_step(state),
                ui,
            );
            return frame.child(done.flex_1());
        }
        let rows: Vec<AnyElement> = self
            .rows
            .iter()
            .map(|row| match row {
                Row::Repo(repo) => self.render_repo(*repo, ui, cx).into_any_element(),
                Row::File(change) => self.render_file(change, ui, cx),
            })
            .collect();
        let files = div()
            .id("conflicts-files")
            .flex_1()
            .min_h_0()
            .p(px(4.))
            .overflow_y_scroll()
            .children(rows);
        frame
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.render_head(ui, cx))
                    .child(files),
            )
            .child(self.render_buttons(window, ui, cx))
    }

    /// "Name | Yours main | Theirs feature/x".
    fn render_head(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let (repo, state) = self.at_work(cx);
        let names = side_names(state, self.git.read(cx).conflict_sides(repo));
        let labels = side_labels(state);
        let side = |at: usize| {
            let name = names[at].clone();
            div()
                .child(div().truncate().child(labels[at]))
                .when(!name.is_empty(), |side| {
                    side.child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::NORMAL)
                            .text_size(px(11.))
                            .text_color(ui.text_muted)
                            .child(name),
                    )
                })
        };
        cells(tr("Name"), [side(0), side(1)])
            .flex_none()
            .h(px(HEAD))
            .px(px(14.))
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(12.))
            .line_height(px(15.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ui.text_soft)
    }

    fn render_repo(&self, repo: usize, ui: UiColors, cx: &Context<Self>) -> Div {
        let git = self.git.read(cx);
        let entry = git.repos().get(repo);
        let branch = entry.and_then(|entry| entry.status.branch.label());
        div()
            .h(px(ROW))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(git.repo_name(repo)),
            )
            .child(icon(IconName::Branch, ui.text_muted).size(px(12.)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.text_muted)
                    .child(branch.unwrap_or_default()),
            )
    }

    fn render_file(&self, change: &Change, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.selected.contains(&change.path);
        let (folder, name) = change
            .relative
            .rsplit_once('/')
            .unwrap_or(("", &change.relative));
        let folder = flux_platform::PathStyle::NATIVE.native(folder).into_owned();
        let sides = side_changes(change.conflict)
            .map(|text| div().truncate().text_color(ui.text_muted).child(text));
        let path = change.path.clone();
        let file = div()
            .flex()
            .items_center()
            .gap(px(7.))
            .child(file_icon(name, &ui).render().flex_none().size(px(14.)))
            .child(
                div()
                    .flex_shrink()
                    .min_w_0()
                    .truncate()
                    .child(name.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(20.))
                    .truncate()
                    .text_size(px(11.5))
                    .text_color(ui.text_muted)
                    .child(folder),
            );
        let id = SharedString::from(change.path.to_string_lossy().into_owned());
        cells(file, sides)
            .id(id)
            .h(px(ROW))
            .px(px(10.))
            .rounded(px(ui::RADIUS_MD))
            .text_size(px(12.5))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .when(!selected, |row| row.hover(move |row| row.bg(ui.hover)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click(&path, event, window, cx)
            }))
            .into_any_element()
    }

    /// "Merge…", and the two that take a side whole; why a file can't be merged.
    fn render_buttons(&self, window: &Window, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let (_, state): (usize, RepoState) = self.at_work(cx);
        let [ours, theirs] = accept_labels(state);
        let any = !self.selected.is_empty() && !self.busy;
        let can_merge = self.can_merge();
        let note = self
            .at_cursor()
            .and_then(|change| whole_note(change.conflict, self.is_binary(&change.path)));
        let keys = |action: &dyn Action| ui::shortcut_in(action, &self.focus_handle, window, cx);
        let merge_keys = keys(&MergeSelected);
        let accepts = [
            (ConflictSide::Ours, ours, keys(&AcceptLeftColumn)),
            (ConflictSide::Theirs, theirs, keys(&AcceptRightColumn)),
        ];
        let accepts = accepts.map(|(side, label, keys)| {
            ui::text_button(label, label, false, ui)
                .w_full()
                .justify_center()
                .tooltip(ui::tooltip(label, keys))
                .when(!any, |button| button.opacity(ui::UNAVAILABLE_OPACITY))
                .when(any, |button| {
                    button.on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.accept(side, cx)),
                    )
                })
        });
        div()
            .flex_none()
            .w(px(BUTTONS))
            .p(px(11.))
            .flex()
            .flex_col()
            .gap(px(7.))
            .border_l_1()
            .border_color(ui.divider)
            .when(note.is_none(), |buttons| {
                buttons.child(
                    ui::primary_button("conflicts-merge", tr("Merge…"), can_merge, ui)
                        .w_full()
                        .justify_center()
                        .tooltip(ui::tooltip(tr("Open the merge"), merge_keys))
                        .when(can_merge, |button| {
                            button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.merge(window, cx)
                            }))
                        }),
                )
            })
            .children(accepts)
            .children(note.map(|note| {
                div()
                    .pt(px(2.))
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(ui.text_muted)
                    .child(note)
            }))
    }
}
