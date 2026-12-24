use flux_git::RefKind;
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, FontWeight, Hsla, SharedString, Window, div, px};

use crate::model::log::view::section_refs;
use crate::ui::log::view::{GitLogView, label_style};
use crate::{self as git};
use flux_base::components::RADIUS_SM;
use flux_base::i18n::tr;
use flux_base::icons::{self, IconName, icon};
use flux_base::motion::unfold_style;
use flux_base::theme::Theme;

const BRANCHES_WIDTH: f32 = 190.;

/// The collapsible sections of the branches pane, in order: key, title, the refs they list.
pub(in crate::ui::log::view) const BRANCH_SECTIONS: [(&str, &str, RefKind); 3] = [
    ("local", "Local", RefKind::Local),
    ("remote", "Remote", RefKind::Remote),
    ("tags", "Tags", RefKind::Tag),
];

impl GitLogView {
    /// A click on a branch in the pane: the log shows that branch (again — all).
    pub(in crate::ui::log::view) fn filter_by_branch(
        &mut self,
        branch: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.set_filter(|filter| filter.revs = branch.into_iter().collect(), cx);
    }

    /// Where the rows of each open section of the branches pane are (after HEAD's row and the
    /// headers), for the disclosure: the pane's rows are drawn anew each frame.
    pub(in crate::ui::log::view) fn track_sections(&mut self, cx: &App) {
        let refs = self.git.read(cx).refs(self.repo);
        let mut at = 1;
        let mut open = Vec::new();
        for (key, _, kind) in BRANCH_SECTIONS {
            let count = section_refs(&refs, kind).len();
            if count == 0 {
                continue;
            }
            at += 1;
            if !self.collapsed.contains(key) {
                open.push((key, at..at + count));
                at += count;
            }
        }
        self.disclosure.rows_changed(|key| {
            open.iter()
                .find(|(section, _)| section == key)
                .map(|(_, rows)| rows.clone())
        });
    }

    pub(in crate::ui::log::view) fn render_branches(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let refs = self.git.read(cx).refs(self.repo);
        let filtered = self.filter.revs.first().cloned();
        let mut rows: Vec<AnyElement> = Vec::new();
        let row = |id: SharedString,
                   label: SharedString,
                   glyph: IconName,
                   color: Hsla,
                   rev: Option<String>,
                   checkout: Option<(String, RefKind)>,
                   unfold: f32,
                   cx: &mut Context<Self>| {
            let selected = rev == filtered;
            let repo = self.repo;
            let element = div()
                .id(id)
                .h(px(24.))
                .mx_1()
                .pl(px(18.))
                .pr_2()
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(RADIUS_SM))
                .cursor_pointer()
                .when(selected, |row| row.bg(ui.list_selected_inactive))
                .when(!selected, |row| row.hover(|style| style.bg(ui.hover)))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() == 2 {
                        if let Some((name, kind)) = &checkout {
                            window.dispatch_action(
                                Box::new(git::CheckoutRef {
                                    repo,
                                    name: name.clone(),
                                    kind: *kind,
                                }),
                                cx,
                            );
                        }
                        return;
                    }
                    let branch = if this.filter.revs.first() == rev.as_ref() {
                        None
                    } else {
                        rev.clone()
                    };
                    this.filter_by_branch(branch, cx);
                }))
                .child(icon(glyph, color).size(px(13.)))
                .child(div().min_w_0().truncate().child(label));
            unfold_style(element, unfold).into_any_element()
        };
        let head_label: SharedString = match refs.current() {
            Some(branch) => format!("HEAD ({})", branch.name).into(),
            None => "HEAD".into(),
        };
        rows.push(row(
            "branch-head".into(),
            head_label,
            IconName::Commit,
            ui.accent,
            Some("HEAD".into()),
            None,
            1.,
            cx,
        ));
        for (key, title, kind) in BRANCH_SECTIONS {
            let list = section_refs(&refs, kind);
            if list.is_empty() {
                continue;
            }
            let collapsed = self.collapsed.contains(key);
            rows.push(
                div()
                    .id(SharedString::from(format!("branch-section-{key}")))
                    .h(px(24.))
                    .mx_1()
                    .px_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .hover(|style| style.bg(ui.hover))
                    .text_color(ui.text_muted)
                    .font_weight(FontWeight::MEDIUM)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if !this.collapsed.remove(key) {
                            this.collapsed.insert(key);
                        }
                        this.disclosure.toggled(key, !this.collapsed.contains(key));
                        cx.notify();
                    }))
                    .child(
                        icons::chevron(self.disclosure.chevron(&key, !collapsed, window), ui.dim)
                            .size(px(12.)),
                    )
                    .child(tr(title))
                    .child(div().text_color(ui.dim).child(list.len().to_string()))
                    .into_any_element(),
            );
            if collapsed {
                continue;
            }
            for reference in list.iter() {
                let (glyph, color) = label_style(kind, reference.current, &ui);
                let checkout = Some((reference.name.clone(), kind));
                rows.push(row(
                    format!("branch-{key}-{}", reference.name).into(),
                    reference.name.clone().into(),
                    if kind == RefKind::Tag {
                        IconName::Tag
                    } else {
                        glyph
                    },
                    color,
                    Some(reference.name.clone()),
                    checkout,
                    self.disclosure.unfold(rows.len(), window),
                    cx,
                ));
            }
        }
        div()
            .id("git-log-branches")
            .flex_none()
            .w(px(BRANCHES_WIDTH))
            .h_full()
            .py_1()
            .border_r_1()
            .border_color(ui.divider)
            .overflow_y_scroll()
            .children(rows)
    }
}
