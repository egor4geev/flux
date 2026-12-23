//! The branch in the title bar.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use flux_git::RepoState;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, MouseButton, Pixels, Point, SharedString, Window,
    div, point, px,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::motion::{self, Appear};
use crate::base::theme::{self, Theme};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf};

/// Where the popover goes under the chip.
const CHIP_GAP: f32 = 4.;

/// The branch of the active file's repository (or the project's), the commits to pull ↓ and to
/// push ↑, an operation in progress; a press opens the branches under it. `label_width` — the
/// longest name; `None` — the icon and the counts alone.
pub fn branch_chip(
    git: &GitStore,
    active: Option<&Path>,
    label_width: Option<f32>,
    is_open: impl Fn(&App) -> bool + 'static,
    on_open: impl Fn(Option<Point<Pixels>>, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Option<AnyElement> {
    let ui = Theme::ui(cx);
    let mut label: SharedString = git.branch_label(active)?;
    let repo = git.current_repo(active);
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
    // The name may be cut short: the tooltip has it whole.
    let tooltip = trf("Branch: {0}", &[&label]);
    let chip = div()
        .id("title-branch")
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(28.))
        .pl_2()
        .pr_1p5()
        .rounded(px(RADIUS_SM))
        .whitespace_nowrap()
        .text_size(px(theme::TEXT_MD))
        .text_color(ui.text_soft)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(motion::press)
        .tooltip(ui::tooltip(tooltip, ui::shortcut_for(&git::Branches, cx)))
        // A press while the popup is open only closes it (the popup's own "click outside"): the
        // capture phase sees the popup before it goes.
        .capture_any_mouse_down({
            let was_open = was_open.clone();
            move |_, _, cx| was_open.set(is_open(cx))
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
                on_open(anchor, window, cx);
            }
        })
        .child(icon(IconName::Branch, ui.text_muted).size(px(14.)))
        // Another branch checked out: its name fades in (`crate::base::motion`).
        .children(label_width.map(|width| {
            Appear::fade().apply(
                ElementId::NamedChild(Box::new("name".into()), label.clone()),
                div().max_w(px(width)).truncate().child(label.clone()),
            )
        }))
        .child(counter("behind", IconName::ArrowDown, behind, ui.info))
        .child(counter("ahead", IconName::ArrowUp, ahead, ui.vcs_added))
        .child(icon(IconName::ChevronDown, ui.dim).size(px(10.)));
    Some(
        div()
            .flex_none()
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

/// A commit, a push, a fetch: a count that grew bumps (`crate::base::badge`); out of the flow while
/// it is zero, it keeps its count to bump when it comes.
fn counter(id: &'static str, glyph: IconName, count: u32, color: Hsla) -> impl IntoElement {
    crate::base::badge::bump(
        id,
        count as usize,
        match count {
            0 => div().absolute(),
            _ => div()
                .flex()
                .items_center()
                .gap(px(1.))
                .text_size(px(theme::TEXT_SM))
                .text_color(color)
                .child(icon(glyph, color).size(px(10.)))
                .child(count.to_string()),
        },
    )
}
