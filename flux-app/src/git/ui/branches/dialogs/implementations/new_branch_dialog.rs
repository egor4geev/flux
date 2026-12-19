use std::collections::HashSet;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement, Render, SharedString, WeakEntity, Window, div, px,
};

use crate::base::components::{self as ui, CheckState};
use crate::base::input::{InputEvent, TextInput};
use crate::base::theme::{self, Theme};
use crate::git::GitStore;
use crate::git::model::branches::dialogs::{common_prefixes, new_branch_error};
use crate::git::ui::branches::dialogs::{Confirm, Dismiss, Done, NewBranchDialog, create_branch};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

/// How many prefixes the New Branch dialog offers.
const PREFIXES: usize = 4;

const DIALOG_WIDTH: f32 = 460.;

impl EventEmitter<DismissEvent> for NewBranchDialog {}

impl NewBranchDialog {
    pub(in crate::git::ui::branches::dialogs) fn new(
        workspace: WeakEntity<Workspace>,
        git: Entity<GitStore>,
        repo: usize,
        start: String,
        initial: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let mut input = TextInput::new(tr("Branch name"), cx).code();
            input.set_text(initial, cx);
            input.select_all(cx);
            input
        });
        let subscription = cx.subscribe_in(&input, window, |this, _, event, _, cx| match event {
            InputEvent::Changed => {
                this.edited = true;
                this.validate(cx);
            }
        });
        let git = git.read(cx);
        let refs = git.refs(repo);
        let existing: HashSet<String> = refs
            .local
            .iter()
            .map(|branch| branch.name.clone())
            .collect();
        let prefixes = common_prefixes(
            refs.local.iter().map(|branch| branch.name.as_str()),
            PREFIXES,
        );
        let mut dialog = Self {
            workspace,
            repo,
            start,
            input,
            checkout: true,
            overwrite: false,
            existing,
            current: git.current_branch(repo),
            repo_name: (git.repos().len() > 1).then(|| git.repo_name(repo)),
            prefixes,
            error: None,
            edited: !initial.is_empty(),
            _subscription: subscription,
        };
        dialog.validate(cx);
        dialog
    }

    fn name(&self, cx: &App) -> String {
        self.input.read(cx).text().trim().to_string()
    }

    fn exists(&self, cx: &App) -> bool {
        self.existing.contains(&self.name(cx))
    }

    fn validate(&mut self, cx: &mut Context<Self>) {
        let name = self.name(cx);
        self.error = new_branch_error(
            &name,
            &self.existing,
            self.current.as_deref(),
            self.overwrite,
        );
        cx.notify();
    }

    /// A prefix chip: the name gets that prefix instead of the one it had.
    fn apply_prefix(&mut self, prefix: String, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name(cx);
        let rest = self
            .prefixes
            .iter()
            .find_map(|known| name.strip_prefix(known.as_str()))
            .unwrap_or(&name)
            .to_string();
        self.input.update(cx, |input, cx| {
            input.set_text(&format!("{prefix}{rest}"), cx)
        });
        window.focus(&self.input.focus_handle(cx));
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.validate(cx);
        if self.error.is_some() {
            self.edited = true;
            return cx.notify();
        }
        let name = self.name(cx);
        let (repo, start, checkout) = (self.repo, self.start.clone(), self.checkout);
        let overwrite = self.overwrite && self.exists(cx);
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| {
                create_branch(
                    workspace,
                    repo,
                    name,
                    start,
                    checkout,
                    overwrite,
                    Done::none(),
                    window,
                    cx,
                )
            })
            .ok();
    }
}

// Focus is the field's: nothing else in the dialog takes it, so clicks on the checkboxes and the
// prefixes keep typing in the field.
impl Focusable for NewBranchDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for NewBranchDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let valid = self.error.is_none();
        let error = self.error.clone().filter(|_| self.edited);
        let exists = self.exists(cx);
        let checkbox = |id: &'static str, label: &'static str, on: bool| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_1p5()
                .cursor_pointer()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .hover(move |style| style.text_color(ui.foreground))
                .child(ui::checkbox((id, 0usize), CheckState::from_bool(on), ui))
                .child(label)
        };
        let prefixes: Vec<_> = self
            .prefixes
            .iter()
            .enumerate()
            .map(|(index, prefix)| {
                let chosen = prefix.clone();
                div()
                    .id(("branch-prefix", index))
                    .h(px(20.))
                    .px_2()
                    .flex()
                    .items_center()
                    .rounded(px(10.))
                    .bg(ui.hover)
                    .cursor_pointer()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .hover(move |style| style.bg(ui.pressed).text_color(ui.foreground))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.apply_prefix(chosen.clone(), window, cx)
                    }))
                    .child(prefix.clone())
            })
            .collect();
        ui::popover(ui)
            .key_context("NewBranchDialog")
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .w(px(DIALOG_WIDTH))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Create New Branch")),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(match &self.repo_name {
                                Some(repo) => {
                                    format!("{} · {repo}", trf("from '{0}'", &[&self.start]))
                                }
                                None => trf("from '{0}'", &[&self.start]),
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(self.input.clone())
                            .when(!prefixes.is_empty(), |field| {
                                field.child(div().flex().flex_wrap().gap_1p5().children(prefixes))
                            }),
                    )
                    // The dialog grows to a message, which fades in (another one too), and shrinks
                    // back when it goes.
                    .child(crate::base::motion::glide_height(
                        "new-branch-error",
                        div().children(error.map(|error| {
                            let key = SharedString::from(error.to_string());
                            crate::base::motion::Appear::fade().apply(
                                key,
                                div()
                                    .pt_1p5()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.error)
                                    .child(error),
                            )
                        })),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        checkbox("new-branch-checkout", tr("Checkout branch"), self.checkout)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.checkout = !this.checkout;
                                cx.notify();
                            })),
                    )
                    .when(exists, |options| {
                        options.child(
                            checkbox(
                                "new-branch-overwrite",
                                tr("Overwrite existing branch"),
                                self.overwrite,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.overwrite = !this.overwrite;
                                    this.validate(cx);
                                },
                            )),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui::text_button("new-branch-cancel", tr("Cancel"), false, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(
                        ui::primary_button("new-branch-create", tr("Create"), valid, ui).when(
                            valid,
                            |button| {
                                button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.confirm(window, cx)
                                }))
                            },
                        ),
                    ),
            )
    }
}
