//! Opening the popup, and the branch chip of the title bar that opens it.

use std::cell::Cell;
use std::rc::Rc;

use flux_git::RepoState;
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, MouseButton, Pixels, Point, SharedString, Window, div, point, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::git;
use crate::git::ui::branches::popup::BranchesPopup;
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

/// The popover, its parts and its rows.
pub(in crate::git::ui::branches::popup) const WIDTH: f32 = 440.;

/// Where the popover goes under the branch chip.
const CHIP_GAP: f32 = 4.;

/// Opens the popup (or closes it, when open): under the branch chip when `anchor` is given (a
/// click on it), otherwise where the work is (as the ⌃V menu: under the caret, or in the middle).
pub fn open(
    workspace: &mut Workspace,
    anchor: Option<Point<Pixels>>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let anchor = anchor.unwrap_or_else(|| {
        crate::workspace::Workspace::where_the_work_is(workspace, WIDTH, window, cx)
    });
    let active = workspace.active_path(cx);
    let current_repo = git.read(cx).current_repo(active.as_deref());
    workspace.toggle_modal(window, cx, move |window, cx| {
        BranchesPopup::new(git, current_repo, window, cx)
    });
    // A second ⇧⌘B closed the popup: then there is nothing to place.
    workspace.anchor_modal(anchor);
}

/// The branch chip of the title bar: the branch of the active file's repository (or the
/// project's), the commits to pull ↓ and to push ↑, an operation in progress; a click opens the
/// popup under it.
pub fn branch_chip(workspace: &Workspace, cx: &Context<Workspace>) -> Option<AnyElement> {
    let ui = Theme::ui(cx);
    let git = workspace.git().read(cx);
    let active = workspace.active_path(cx);
    let mut label: SharedString = git.branch_label(active.as_deref())?;
    let repo = git.current_repo(active.as_deref());
    let (ahead, behind) = repo
        .and_then(|repo| git.repos().get(repo))
        .map_or((0, 0), |entry| {
            (entry.status.branch.ahead, entry.status.branch.behind)
        });
    let operation = repo.map(|repo| git.operation(repo));
    let state = operation.as_deref().and_then(|operation| {
        Some(match operation.state {
            RepoState::Merging => tr("Merging").to_string(),
            RepoState::Rebasing => {
                // HEAD is detached while a rebase runs: the chip names the branch being rebased.
                if let Some(branch) = &operation.rebase_branch {
                    label = branch.clone().into();
                }
                match operation.step {
                    Some((step, total)) => trf("Rebasing {0}/{1}", &[&step, &total]),
                    None => tr("Rebasing").to_string(),
                }
            }
            RepoState::CherryPicking => tr("Cherry-picking").to_string(),
            RepoState::Reverting => tr("Reverting").to_string(),
            RepoState::Normal | RepoState::Bisecting => return None,
        })
    });
    let bounds = Rc::new(Cell::new(None::<Bounds<Pixels>>));
    let was_open = Rc::new(Cell::new(false));
    let workspace = cx.weak_entity();
    let keys = ui::shortcut_for(&git::Branches, cx);
    let counter = |glyph: IconName, count: u32, color| {
        div()
            .flex()
            .items_center()
            .gap(px(1.))
            .text_color(color)
            .child(icon(glyph, color).size(px(10.)))
            .child(count.to_string())
    };
    let chip = div()
        .id("title-branch")
        .flex()
        .items_center()
        .gap_1()
        .h(px(22.))
        .px_2()
        .rounded(px(11.))
        .bg(UiColors::tint(ui.violet, 0.12))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.violet)
        .cursor_pointer()
        .hover(move |style| style.bg(UiColors::tint(ui.violet, 0.2)))
        .active(crate::base::motion::press)
        .tooltip(ui::tooltip(tr("Branches"), keys))
        // A press while the popup is open only closes it (the popup's own "click outside"): the
        // capture phase sees the popup before it goes.
        .capture_any_mouse_down({
            let (was_open, workspace) = (was_open.clone(), workspace.clone());
            move |_, _, cx| {
                let open = workspace
                    .upgrade()
                    .is_some_and(|workspace| workspace.read(cx).modal_is::<BranchesPopup>());
                was_open.set(open);
            }
        })
        // As a macOS pop-up button: the popup opens on the press.
        .on_mouse_down(MouseButton::Left, {
            let bounds = bounds.clone();
            move |_, window, cx| {
                cx.stop_propagation();
                if was_open.get() {
                    return;
                }
                let anchor = bounds
                    .get()
                    .map(|bounds| point(bounds.left(), bounds.bottom() + px(CHIP_GAP)));
                workspace
                    .update(cx, |workspace, cx| open(workspace, anchor, window, cx))
                    .ok();
            }
        })
        .child(icon(IconName::Branch, ui.violet).size(px(12.)))
        // Another branch checked out: its name fades in (`crate::base::motion`).
        .child(crate::base::motion::Appear::fade().apply(
            gpui::ElementId::NamedChild(Box::new("name".into()), label.clone()),
            div().child(label),
        ))
        // A commit, a push, a fetch: a count that grew bumps (`crate::base::badge`); out of the flow
        // while it is zero, it keeps its count to bump when it comes.
        .child(crate::base::badge::bump(
            "behind",
            behind as usize,
            match behind {
                0 => div().absolute(),
                _ => counter(IconName::ArrowDown, behind, ui.vcs_modified),
            },
        ))
        .child(crate::base::badge::bump(
            "ahead",
            ahead as usize,
            match ahead {
                0 => div().absolute(),
                _ => counter(IconName::ArrowUp, ahead, ui.vcs_added),
            },
        ));
    Some(
        div()
            .flex()
            .items_center()
            .gap_1p5()
            // The chip's place on screen, for the popup to open right under it.
            .on_children_prepainted(move |children, _, _| bounds.set(children.first().copied()))
            .child(chip)
            .children(state.map(|state| ui::badge(state, ui.warning)))
            .into_any_element(),
    )
}
