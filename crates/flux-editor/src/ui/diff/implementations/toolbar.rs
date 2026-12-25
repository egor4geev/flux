//! The bar over the texts — the file, how many differences, how they are shown — and the captions
//! of the sides.

use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, Focusable, FontWeight, SharedString, Window,
    canvas, div, px,
};

use crate::api::DiffSide;
use crate::model::diff::missing_note;
use crate::ui::diff::{
    DiffView, JumpToSource, MIDDLE, NextDifference, PreviousDifference, ProposalOwner, RollbackFile,
};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::theme::{Theme, UiColors};

const HEIGHT: f32 = 38.;

const CAPTIONS_HEIGHT: f32 = 26.;

/// The text of the captions, and where it starts.
const CAPTION_TEXT: f32 = 11.5;

const INSET: f32 = 14.;

/// In a view narrower than this the bar's labels give their room to the file's name.
const NARROW: f32 = 620.;

impl DiffView {
    /// The key of an action here, as a tooltip shows it.
    pub(in crate::ui::diff) fn shortcut(
        &self,
        action: &dyn Action,
        window: &Window,
        cx: &App,
    ) -> Option<SharedString> {
        ui::shortcut_in(action, &Focusable::focus_handle(self, cx), window, cx)
    }

    pub(in crate::ui::diff) fn render_toolbar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let keys = |action: &dyn Action| self.shortcut(action, window, cx);
        let count = self
            .model
            .as_ref()
            .filter(|_| self.comparable())
            .map(|model| model.hunks.len());
        let room = !self.narrow || self.brief;
        let counter = count.filter(|_| room).map(|count| match count {
            count if self.brief => count.to_string(),
            0 => tr("No differences").to_string(),
            count => trf("Differences: {0}", &[&count]),
        });
        let name = self.file_name();
        let some = count.is_some_and(|count| count > 0);
        let go = |id: &'static str, glyph: IconName, tip, forward: bool, cx: &mut Context<Self>| {
            ui::icon_button(id, glyph, ui)
                .tooltip(tip)
                .when(!some, |button| button.opacity(0.4))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.go_to_difference(forward, window, cx)
                }))
        };
        let previous = ui::tooltip(tr("Previous Difference"), keys(&PreviousDifference));
        let next = ui::tooltip(tr("Next Difference"), keys(&NextDifference));
        let roll_back = ui::tooltip(tr("Rollback File…"), keys(&RollbackFile));
        let source = ui::tooltip(tr("Jump to Source"), keys(&JumpToSource));
        div()
            .relative()
            .flex_none()
            .h(px(HEIGHT))
            .pl(px(INSET))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(5.))
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(13.))
            .child(self.watch_width(cx))
            .child(file_icon(&name, &ui).render().flex_none().size(px(14.)))
            .child(
                div()
                    .flex_shrink()
                    .min_w(px(40.))
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(ui.text_muted)
                    .child(self.folder(cx)),
            )
            .children(counter.map(|counter| {
                div()
                    .flex_none()
                    .mr(px(4.))
                    .text_size(px(12.))
                    .text_color(ui.text_muted)
                    .child(counter)
            }))
            .child(go("diff-previous", IconName::ArrowUp, previous, false, cx))
            .child(go("diff-next", IconName::ArrowDown, next, true, cx))
            .when(self.comparable() && !self.brief, |bar| {
                bar.child(self.render_looks(ui, cx))
            })
            .when(self.can_roll_back(cx), |bar| {
                bar.child(
                    ui::icon_button("diff-rollback", IconName::Rollback, ui)
                        .tooltip(roll_back)
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.roll_back_file(cx)),
                        ),
                )
            })
            .when(self.can_jump(), |bar| {
                bar.child(
                    ui::icon_button("diff-jump", IconName::ArrowUpRight, ui)
                        .tooltip(source)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.jump_to_source(window, cx)
                        })),
                )
            })
    }

    /// Side by side | Unified.
    fn render_looks(&self, ui: UiColors, cx: &Context<Self>) -> impl IntoElement + use<> {
        let looks = [
            (IconName::LayoutSplit, tr("Side by Side"), !self.unified),
            (IconName::Unified, tr("Unified"), self.unified),
        ];
        let narrow = self.narrow;
        let parts = looks.map(|(glyph, label, on)| -> AnyElement {
            let color = if on { ui.foreground } else { ui.text_muted };
            div()
                .id(label)
                .group(label)
                .h_full()
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(12.))
                .child(
                    icon(glyph, color)
                        .size(px(14.))
                        .group_hover(label, move |icon| icon.text_color(ui.foreground)),
                )
                .map(|part| match narrow {
                    true => part.tooltip(ui::tooltip(label, None)),
                    false => part.child(label),
                })
                .into_any_element()
        });
        let view = cx.entity().downgrade();
        let choose = move |index: usize, window: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| view.set_unified(index == 1, window, cx))
                .ok();
        };
        self.looks
            .control(
                "diff-look",
                usize::from(self.unified),
                22.,
                parts,
                choose,
                ui,
            )
            .mx(px(4.))
    }

    /// Notices how wide the bar is, for its labels.
    fn watch_width(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity();
        canvas(
            move |bounds, window, cx| {
                let narrow = bounds.size.width < px(NARROW);
                if view.read(cx).narrow != narrow {
                    window.on_next_frame(move |_, cx| {
                        view.update(cx, |view, cx| {
                            view.narrow = narrow;
                            cx.notify();
                        })
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    pub(in crate::ui::diff) fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The file's folder, from the root of its repository.
    fn folder(&self, cx: &App) -> String {
        let git = self.git.read(cx);
        let relative = git
            .repo_for(&self.key)
            .and_then(|repo| repo.repo.relative(&self.key));
        let path = relative.map_or_else(|| self.path.clone(), Into::into);
        path.parent()
            .map(|folder| folder.display().to_string())
            .unwrap_or_default()
    }

    /// What the sides are: "HEAD · 4d7de13" and "Working copy" — or a comparison's labels.
    fn captions(&self, cx: &App) -> (String, String) {
        let (old_there, new_there) = match self.is_picture() {
            true => self.pictures_there(),
            false => (!self.new_file, self.working.is_some()),
        };
        if let Some(compare) = &self.compare {
            let caption = |side: &DiffSide, there: bool| match (there, side) {
                (false, side) => missing_note(side),
                (true, DiffSide::Revision { label, .. } | DiffSide::Text { label, .. }) => {
                    label.clone()
                }
                (true, DiffSide::WorkingCopy) => tr("Working copy").to_string(),
            };
            return (
                caption(&compare.left, old_there),
                caption(&compare.right, new_there),
            );
        }
        if let Some(proposal) = &self.proposal {
            let by = match &proposal.owner {
                ProposalOwner::Plugin(plugin) => trf("Proposed by {0}", &[&plugin.name]),
                ProposalOwner::Claude { agent, .. } => trf("Proposed by {0}", &[agent]),
            };
            let current = match self.new_file {
                true => tr("New file"),
                false => tr("Current version"),
            };
            return (current.to_string(), by);
        }
        let head = || {
            let repo = self.git.read(cx).repo_for(&self.key);
            repo.and_then(|repo| repo.status.branch.oid.clone())
                .map(|oid| trf("HEAD · {0}", &[&oid.chars().take(7).collect::<String>()]))
                .unwrap_or_else(|| tr("HEAD").to_string())
        };
        let left = match old_there {
            true => head(),
            false => tr("New file").to_string(),
        };
        let right = match new_there {
            true => tr("Working copy"),
            false => tr("Deleted"),
        };
        (left, right.to_string())
    }

    pub(in crate::ui::diff) fn render_captions(
        &self,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let (left, right) = self.captions(cx);
        let row = div()
            .flex_none()
            .h(px(CAPTIONS_HEIGHT))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(CAPTION_TEXT))
            .text_color(ui.text_muted);
        if self.unified && !self.is_picture() {
            return row
                .px(px(INSET))
                .gap(px(8.))
                .child(div().flex_shrink().min_w_0().truncate().child(left))
                .child(
                    icon(IconName::ArrowRight, ui.text_muted)
                        .flex_none()
                        .size(px(12.)),
                )
                .child(div().flex_shrink().min_w_0().truncate().child(right));
        }
        let caption = |text: String| {
            div()
                .flex_1()
                .min_w_0()
                .pl(px(INSET))
                .truncate()
                .child(text)
        };
        // Between two pictures there is only a line.
        let between = if self.is_picture() { 1. } else { MIDDLE };
        row.child(caption(left))
            .child(div().flex_none().w(px(between)))
            .child(caption(right))
    }
}
