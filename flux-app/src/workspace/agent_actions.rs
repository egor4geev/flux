//! Window-level agent actions, popups and proposal tabs wired to [`Workspace`].

use std::path::Path;

use flux_agent::UserInput;
use gpui::{
    AnyElement, App, Bounds, Context, Corner, Div, Entity, InteractiveElement, Pixels, Point,
    Window, point, px,
};

use super::Workspace;
use crate::agents::actions::{
    Ask, Code, DocumentWithClaude, ExplainWithClaude, FindProblemsWithClaude,
    FixProblemsWithClaude, FixWithClaude, Request, SendPathsToClaude, SendSelectionToAgent,
    WriteTestsWithClaude, cli_path, lines_for, path_mention, problems_here, request,
};
use crate::agents::history::SessionsPopup;
use crate::agents::region_status::{ANCHOR_GAP, RegionPopover, WIDTH};
use crate::agents::session::AgentSession;
use crate::i18n::{tr, trf};

/// The editor-level agent action handlers of the window (registered while agents are enabled).
pub(super) fn editor_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &ExplainWithClaude, window, cx| {
        ask_about_editor(this, Ask::Explain, window, cx)
    }))
    .on_action(cx.listener(|this, _: &FixWithClaude, window, cx| {
        ask_about_editor(this, Ask::Fix, window, cx)
    }))
    .on_action(cx.listener(|this, _: &FindProblemsWithClaude, window, cx| {
        ask_about_editor(this, Ask::FindProblems, window, cx)
    }))
    .on_action(cx.listener(|this, _: &WriteTestsWithClaude, window, cx| {
        ask_about_editor(this, Ask::WriteTests, window, cx)
    }))
    .on_action(cx.listener(|this, _: &DocumentWithClaude, window, cx| {
        ask_about_editor(this, Ask::Document, window, cx)
    }))
    .on_action(
        cx.listener(|this, action: &FixProblemsWithClaude, window, cx| {
            let root = this.root().map(Path::to_path_buf);
            let first = action.problems.iter().map(|problem| problem.line).min();
            let last = action.problems.iter().map(|problem| problem.line).max();
            let code = Code {
                path: cli_path(&action.path, root.as_deref()),
                lines: first.zip(last),
            };
            if let Some(request) = request(Ask::Fix, &code, &action.problems) {
                send(this, request, window, cx);
            }
        }),
    )
    .on_action(cx.listener(|this, action: &SendPathsToClaude, window, cx| {
        let root = this.root().map(Path::to_path_buf);
        let mentions = action
            .0
            .iter()
            .map(|path| path_mention(path, root.as_deref()))
            .collect();
        this.send_mentions_to_claude(mentions, window, cx);
    }))
    .on_action(
        cx.listener(|this, action: &SendSelectionToAgent, window, cx| {
            this.send_selection_to_agent(&action.0, window, cx);
        }),
    )
}

/// A request about the active document's selection, in a new session.
fn ask_about_editor(
    workspace: &mut Workspace,
    ask: Ask,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(editor) = workspace.active_editor() else {
        return;
    };
    let root = workspace.root().map(Path::to_path_buf);
    let request = {
        let editor = editor.read(cx);
        let Some(path) = editor.document().path() else {
            let agent_name = crate::base::agent_registry::default_agent_name(cx)
                .unwrap_or_else(|| tr("the agent").to_string());
            workspace.show_message(
                trf(
                    "Save the file first: {0} reads it from the disk",
                    &[&agent_name],
                )
                .into(),
                cx,
            );
            return;
        };
        let problems = if ask == Ask::Fix {
            problems_here(editor)
        } else {
            Vec::new()
        };
        if ask == Ask::Fix && problems.is_empty() {
            workspace.show_message(tr("No problems here").into(), cx);
            return;
        }
        let code = Code {
            path: cli_path(path, root.as_deref()),
            lines: lines_for(ask, editor, &problems),
        };
        request(ask, &code, &problems)
    };
    if let Some(request) = request {
        send(workspace, request, window, cx);
    }
}

/// The request goes to a new session, named after it.
fn send(
    workspace: &mut Workspace,
    request: Request,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let input = UserInput {
        text: request.text,
        images: Vec::new(),
        priority: None,
    };
    if let Some(session) = workspace.ask_claude(input, window, cx) {
        name_session(&session, request.title, cx);
    }
}

fn name_session(session: &Entity<AgentSession>, title: String, cx: &mut App) {
    session.update(cx, |session, cx| session.rename(title, cx));
}

impl Workspace {
    /// Opens the proposal of the CLI's request `request` in a diff tab (or goes to its tab). An
    /// edit that no longer applies isn't opened: its card says why.
    pub(super) fn open_proposal_diff(
        &mut self,
        session: Entity<AgentSession>,
        request: String,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self
            .diff_views()
            .into_iter()
            .find(|view| view.read(cx).is_proposal_of(session.entity_id(), &request));
        if let Some(view) = open {
            if focus {
                self.activate_diff_view(&view, window, cx);
            }
            return;
        }
        let git = self.git().clone();
        let Some(view) = crate::agents::diff::build(session, request, git, window, cx) else {
            return;
        };
        self.add_diff_view_tab(view, focus, window, cx);
    }

    /// "Resume Session…": the sessions at `anchor`, under their button in the console when it is
    /// open, or centered under the title bar.
    pub(super) fn open_claude_history(
        &mut self,
        anchor: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = self.claude.clone();
        self.toggle_modal(window, cx, move |window, cx| {
            SessionsPopup::new(store, window, cx)
        });
        if let Some(popup) = self.modal_view::<SessionsPopup>() {
            self.claude_console
                .update(cx, |console, _| console.note_sessions(&popup));
        }
        let button = self
            .left
            .console_open()
            .then(|| self.claude_console.read(cx).sessions_button())
            .flatten()
            .map(|button| point(button.left() - px(12.), button.bottom() + px(ANCHOR_GAP)));
        if let Some(anchor) = anchor.or(button) {
            self.anchor_modal(anchor);
        }
    }

    /// The country-check status bar pill, wired to this window's [`RegionPopover`] modal.
    pub(super) fn render_region_status(&self, cx: &Context<Self>) -> Option<AnyElement> {
        crate::agents::region_status::status_item(region_popover_open, open_region_popover, cx)
    }
}

fn region_popover_open(window: &Window, cx: &App) -> bool {
    window
        .root::<Workspace>()
        .flatten()
        .is_some_and(|workspace| workspace.read(cx).modal_is::<RegionPopover>())
}

fn open_region_popover(item: Option<Bounds<Pixels>>, window: &mut Window, cx: &mut App) {
    let Some(workspace) = window.root::<Workspace>().flatten() else {
        return;
    };
    workspace.update(cx, |workspace, cx| {
        workspace.toggle_modal(window, cx, RegionPopover::new);
        match item {
            Some(item) => workspace.anchor_modal_at(
                point(item.right(), item.top() - px(ANCHOR_GAP)),
                Corner::BottomRight,
            ),
            None => workspace.anchor_modal(crate::base::popup::window_middle(window, WIDTH)),
        }
    });
}
