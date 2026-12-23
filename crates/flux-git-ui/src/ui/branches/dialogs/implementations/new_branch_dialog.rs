use std::collections::HashSet;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Div, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, InteractiveElement, Render, SharedString, Stateful, Window, div, px,
};

use crate::GitStore;
use crate::model::branches::dialogs::{common_prefixes, new_branch_error};
use crate::ui::branches::dialogs::{Confirm, Dismiss, Done, NewBranchDialog, create_branch};
use flux_base::components::{self as ui, CheckState, RADIUS_XS};
use flux_base::i18n::{tr, trf};
use flux_base::input::{InputEvent, TextInput};
use flux_base::motion;
use flux_base::theme::{self, Theme, UiColors};

/// How many prefixes the New Branch dialog offers.
const PREFIXES: usize = 4;

const DIALOG_WIDTH: f32 = 440.;

impl EventEmitter<DismissEvent> for NewBranchDialog {}

impl NewBranchDialog {
    pub fn new(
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
        let (existing, current, repo_name, prefixes) = {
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
            (
                existing,
                git.current_branch(repo),
                (git.repos().len() > 1).then(|| git.repo_name(repo)),
                prefixes,
            )
        };
        let mut dialog = Self {
            git,
            repo,
            start,
            input,
            checkout: true,
            overwrite: false,
            existing,
            current,
            repo_name,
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
        let git = self.git.clone();
        cx.emit(DismissEvent);
        create_branch(
            git,
            repo,
            name,
            start,
            checkout,
            overwrite,
            Done::none(),
            window,
            cx,
        );
    }
}

// Focus is the field's: nothing else in the dialog takes it, so clicks on the checkboxes and the
// prefixes keep typing in the field.
impl Focusable for NewBranchDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl NewBranchDialog {
    /// What the dialog makes and where it starts from.
    fn render_title(&self, ui: UiColors) -> Div {
        let from = trf("from '{0}'", &[&self.start]);
        let from = match &self.repo_name {
            Some(repo) => format!("{from} · {repo}"),
            None => from,
        };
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
                    .child(from),
            )
    }

    fn render_prefix(
        &self,
        index: usize,
        prefix: &str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let chosen = prefix.to_string();
        div()
            .id(("branch-prefix", index))
            .h(px(22.))
            .px_2()
            .flex()
            .items_center()
            .rounded(px(RADIUS_XS))
            .bg(ui.hover)
            .cursor_pointer()
            .font_family(theme::code_font())
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .hover(move |style| style.bg(ui.pressed).text_color(ui.foreground))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.apply_prefix(chosen.clone(), window, cx)
            }))
            .child(prefix.to_string())
    }

    /// The field, the repository's prefixes, and what is wrong with the name.
    fn render_name(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let error = self.error.clone().filter(|_| self.edited);
        let prefixes: Vec<_> = self
            .prefixes
            .iter()
            .enumerate()
            .map(|(index, prefix)| self.render_prefix(index, prefix, ui, cx))
            .collect();
        // The dialog grows to a message, which fades in (another one too), and shrinks back when
        // it goes.
        let error = motion::glide_height(
            "new-branch-error",
            div().children(error.map(|error| {
                let key = SharedString::from(error.to_string());
                let message = div()
                    .pt_1p5()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.error)
                    .child(error);
                motion::Appear::fade().apply(key, message)
            })),
        );
        let field = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(self.input.clone())
            .when(!prefixes.is_empty(), |field| {
                field.child(div().flex().flex_wrap().gap_1p5().children(prefixes))
            });
        div().flex().flex_col().child(field).child(error)
    }

    fn render_options(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let checkout = option(
            "new-branch-checkout",
            tr("Checkout branch"),
            self.checkout,
            ui,
        );
        let overwrite = option(
            "new-branch-overwrite",
            tr("Overwrite existing branch"),
            self.overwrite,
            ui,
        );
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                checkout.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.checkout = !this.checkout;
                    cx.notify();
                })),
            )
            .when(self.exists(cx), |options| {
                options.child(
                    overwrite.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.overwrite = !this.overwrite;
                        this.validate(cx);
                    })),
                )
            })
    }

    fn render_buttons(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let valid = self.error.is_none();
        let cancel = ui::text_button("new-branch-cancel", tr("Cancel"), false, ui);
        let create = ui::primary_button("new-branch-create", tr("Create"), valid, ui);
        div()
            .flex()
            .justify_end()
            .gap_2()
            .child(cancel.on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))))
            .child(create.when(valid, |button| {
                button.on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx)),
                )
            }))
    }
}

/// A checkbox with its label.
fn option(id: &'static str, label: &'static str, on: bool, ui: UiColors) -> Stateful<Div> {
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
}

impl Render for NewBranchDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        ui::popover(ui)
            .key_context("NewBranchDialog")
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .w(px(DIALOG_WIDTH))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.render_title(ui))
            .child(self.render_name(ui, cx))
            .child(self.render_options(ui, cx))
            .child(self.render_buttons(ui, cx))
    }
}
