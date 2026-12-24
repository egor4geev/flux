//! The rows of the popup: the actions, the nodes of the tree, the branches and tags.

use flux_git::RefKind;
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, Div, FontWeight, Hsla, MouseButton, SharedString,
    TextRun, Window, div, font, px,
};

use crate::model::branches::popup::{BranchRow, Row, RowKind, TopAction};
use crate::ui::branches::popup::implementations::measures::{LIST_INSET, popup_width};
use crate::ui::branches::popup::{BranchesPopup, WIDTH};
use flux_base::components::{self as ui, RADIUS_XS};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::picker::highlighted_text;
use flux_base::theme::{self, Theme, UiColors};

/// A level of the tree, the padding of the first one.
const INDENT: f32 = 17.;

const ROW_PADDING: f32 = 10.;

const ROW_ICON: f32 = 15.;

const CHEVRON: f32 = 12.;

/// The star at the start of a branch: its button.
const STAR: f32 = 20.;

/// What a branch's row has besides its name: the insets, the star, the arrow, the gaps…
const BRANCH_EXTRAS: f32 = 2. + 2. * LIST_INSET + ROW_PADDING + STAR + CHEVRON + 9. + 3. * 8.;

/// …and each of the check mark and the counters.
const MARK: f32 = 30.;

impl BranchesPopup {
    pub(in crate::ui::branches::popup) fn render_row(
        &self,
        index: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };
        let submenu_here = self
            .submenu
            .as_ref()
            .is_some_and(|submenu| submenu.row == index);
        let selected = (index == self.selected && row.selectable()) || submenu_here;
        let content = match &row.kind {
            RowKind::Action(action) => self.render_action(row, *action, window, cx),
            RowKind::CreateNamed(_) => line()
                .child(icon(IconName::Plus, ui.accent_text).size(px(ROW_ICON)))
                .child(label(row, ui.accent_text, ui).flex_1())
                .children(self.repo_note(ui, cx)),
            RowKind::Repo { .. } | RowKind::Section { .. } | RowKind::Folder { .. } => {
                self.render_node(row, window, ui)
            }
            RowKind::Branch(branch) => self.render_branch(index, row, branch, selected, window, cx),
            RowKind::Note(text) => line().text_color(ui.dim).child(text.clone()),
        };
        // The rows of a node the user opened unfold (`flux_base::motion`).
        let unfold = self.disclosure.unfold(index, window);
        div()
            .relative()
            .w_full()
            .h(px(ui::metrics(cx).row))
            .px(px(LIST_INSET))
            .map(|row| motion::unfold_style(row, unfold))
            // The line between groups lies on the edge of two rows: it takes no height.
            .when(row.rule, |outer| {
                outer.pt(px(1.)).child(
                    div()
                        .absolute()
                        .top_0()
                        .left(px(2. * LIST_INSET))
                        .right(px(2. * LIST_INSET))
                        .h(px(1.))
                        .bg(ui.divider),
                )
            })
            .child(
                div()
                    .id(("branch-row", index))
                    .size_full()
                    .flex()
                    .items_center()
                    .pl(px(ROW_PADDING + row.depth as f32 * INDENT))
                    .pr(px(9.))
                    .rounded(px(RADIUS_XS + 1.))
                    .whitespace_nowrap()
                    .when(row.selectable(), |inner| inner.cursor_pointer())
                    .map(|inner| {
                        if selected {
                            inner.bg(ui.list_selected)
                        } else if row.selectable() {
                            inner.hover(move |style| style.bg(ui.hover))
                        } else {
                            inner
                        }
                    })
                    .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                        this.hover_row(index, *hovered, window, cx)
                    }))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.click_row(index, event, window, cx)
                    }))
                    .child(content),
            )
            .into_any_element()
    }

    fn render_action(&self, row: &Row, action: TopAction, window: &Window, cx: &App) -> Div {
        let ui = Theme::ui(cx);
        let keys = self.keys_for(action.action().as_ref(), window, cx);
        let of_one_repo = matches!(action, TopAction::NewBranch | TopAction::CheckoutRevision);
        line()
            .child(icon(action.icon(), ui.text_muted).size(px(ROW_ICON)))
            .child(label(row, ui.foreground, ui).flex_1())
            .children(of_one_repo.then(|| self.repo_note(ui, cx)).flatten())
            .children(keys.map(|keys| ui::keys(&keys, ui)))
    }

    /// With several repositories: the one that a new branch or a checkout of a revision goes to.
    fn repo_note(&self, ui: UiColors, cx: &App) -> Option<Div> {
        let git = self.git.read(cx);
        let repo = self.current_repo.filter(|_| git.repos().len() > 1)?;
        Some(
            div()
                .flex_none()
                .max_w(px(WIDTH / 3.))
                .truncate()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(git.repo_name(repo)),
        )
    }

    /// A repository, a section, a folder of branches.
    fn render_node(&self, row: &Row, window: &Window, ui: UiColors) -> Div {
        // A node the user opened or closed: its chevron turns (`flux_base::motion`).
        let openness = row.node().map_or(0., |key| {
            self.disclosure.chevron(&key, row.expanded, window)
        });
        let chevron = flux_base::icons::chevron(openness, ui.text_muted)
            .flex_none()
            .size(px(CHEVRON));
        let count = |count: usize| {
            div()
                .flex_none()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(count.to_string())
        };
        let folder = if row.expanded {
            IconName::FolderOpen
        } else {
            IconName::Folder
        };
        let node = line().child(chevron);
        match &row.kind {
            RowKind::Repo { branch, .. } => node
                .child(icon(folder, ui.text_muted).size(px(ROW_ICON)))
                .child(label(row, ui.foreground, ui).font_weight(FontWeight::SEMIBOLD))
                .children(
                    branch
                        .clone()
                        .map(|branch| ui::tag(branch, ui).flex_shrink().min_w_0().truncate()),
                ),
            RowKind::Folder { count: under, .. } => node
                .child(icon(folder, ui.text_muted).size(px(ROW_ICON)))
                .child(label(row, ui.text_soft, ui))
                .child(count(*under)),
            RowKind::Section { count: under, .. } => node
                .child(
                    label(row, ui.foreground, ui)
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(count(*under)),
            _ => node,
        }
    }

    fn render_branch(
        &self,
        index: usize,
        row: &Row,
        branch: &BranchRow,
        selected: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let (color, weight) = if branch.current {
            (ui.accent_text, FontWeight::SEMIBOLD)
        } else {
            (ui.foreground, FontWeight::NORMAL)
        };
        let marks = [branch.current, branch.behind > 0, branch.ahead > 0];
        let marks = marks.iter().filter(|shown| **shown).count() as f32;
        let room = f32::from(popup_width(window.viewport_size()))
            - BRANCH_EXTRAS
            - row.depth as f32 * INDENT
            - marks * MARK;
        let cut = name_width(&row.label, weight, window) > room;
        let whole = match &branch.upstream {
            Some(upstream) => format!("{} → {upstream}", branch.name),
            None => branch.name.clone(),
        };
        line()
            .child(self.render_star(index, branch, ui, cx))
            .child(
                div()
                    .id(("branch-name", index))
                    .min_w_0()
                    .child(label(row, color, ui).font_weight(weight))
                    // A name cut short is whole in the tooltip.
                    .when(cut, |name| name.tooltip(ui::tooltip(whole, None))),
            )
            .child(div().flex_1())
            .when(branch.current, |row| {
                row.child(
                    icon(IconName::Check, ui.accent_text)
                        .flex_none()
                        .size(px(ROW_ICON)),
                )
            })
            .when(branch.behind > 0, |row| {
                row.child(counter(IconName::ArrowDown, branch.behind, ui.info))
            })
            .when(branch.ahead > 0, |row| {
                row.child(counter(IconName::ArrowUp, branch.ahead, ui.vcs_added))
            })
            .child(
                icon(
                    IconName::ChevronRight,
                    if selected { ui.text_soft } else { ui.dim },
                )
                .flex_none()
                .size(px(CHEVRON)),
            )
    }

    /// A branch's star: filled for a favorite; otherwise the branch (or tag) glyph, which turns
    /// into a star under the pointer and makes a favorite at a click.
    fn render_star(
        &self,
        index: usize,
        branch: &BranchRow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (glyph, color) = match (branch.favorite, branch.kind) {
            (true, _) => (IconName::StarFilled, ui.amber),
            (false, RefKind::Tag) => (IconName::Tag, ui.text_muted),
            (false, _) => (IconName::Branch, ui.text_muted),
        };
        let tooltip = if branch.favorite {
            tr("Remove from Favorites")
        } else {
            tr("Add to Favorites")
        };
        let (repo, name) = (branch.repo, branch.name.clone());
        let group = SharedString::from(format!("branch-star-{index}"));
        let centered = || {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
        };
        div()
            .id(("branch-star", index))
            .group(group.clone())
            .relative()
            .flex_none()
            .size(px(STAR))
            .mx(px(-3.))
            .tooltip(ui::tooltip(tooltip, None))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.git
                    .update(cx, |git, cx| git.toggle_favorite(repo, &name, cx));
                this.rebuild(cx);
            }))
            .child(
                centered()
                    .group_hover(group.clone(), |style| style.opacity(0.))
                    .child(icon(glyph, color).size(px(ROW_ICON))),
            )
            .child(
                centered()
                    .opacity(0.)
                    .group_hover(group, |style| style.opacity(1.))
                    .child(icon(IconName::Star, ui.amber).size(px(ROW_ICON))),
            )
    }

    /// An action's shortcut where the popup was opened from.
    fn keys_for(&self, action: &dyn Action, window: &Window, cx: &App) -> Option<SharedString> {
        match &self.previous_focus {
            Some(focus) => ui::shortcut_in(action, focus, window, cx),
            None => ui::shortcut_for(action, cx),
        }
    }
}

/// The content of a row.
fn line() -> Div {
    div().flex().items_center().gap_2().flex_1().min_w_0()
}

fn label(row: &Row, color: Hsla, ui: UiColors) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_color(color)
        .child(highlighted_text(
            row.label.clone(),
            &row.positions,
            ui.match_text,
        ))
}

/// Commits to pull or to push.
fn counter(glyph: IconName, count: u32, color: Hsla) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(1.))
        .text_size(px(theme::TEXT_SM))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(icon(glyph, color).size(px(CHEVRON)))
        .child(count.to_string())
}

/// How wide a name is when nothing cuts it.
fn name_width(name: &str, weight: FontWeight, window: &Window) -> f32 {
    let mut font = font(theme::ui_font());
    font.weight = weight;
    let run = TextRun {
        len: name.len(),
        font,
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let name = SharedString::from(name.to_string());
    let line = window
        .text_system()
        .shape_line(name, px(theme::TEXT_MD), &[run], None);
    f32::from(line.width)
}
