use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Window};

use crate::base::components as ui;
use crate::base::input::TextInput;
use crate::debug::api::{AgentDriver, BreakpointsListEvent, DebugPanelEvent, DebuggerEvent};
use crate::debug::ui::panel::{
    ConsolePane, DebugPanel, Pane, PanelFit, Panes, StackList, ValueList,
};
use crate::debug::{BreakpointsList, Debugger};
use crate::i18n::tr;

/// The left column has this much of the width until its edge is moved.
pub(super) const SHARE: f32 = 0.36;

impl EventEmitter<DebugPanelEvent> for DebugPanel {}

impl Focusable for DebugPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DebugPanel {
    pub(crate) fn new(
        debugger: &Entity<Debugger>,
        root: Option<PathBuf>,
        height: ui::BottomIslandHeight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let breakpoints = cx.new(|cx| BreakpointsList::new(debugger, None, cx).compact());
        let field = |hint: &str, cx: &mut Context<Self>| {
            let hint = hint.to_string();
            cx.new(|cx| TextInput::new(hint, cx).code().compact())
        };
        let subscriptions = [
            cx.observe(debugger, |_, _, cx| cx.notify()),
            cx.subscribe(debugger, Self::on_debugger_event),
            cx.subscribe_in(&breakpoints, window, |_, _, event, _, cx| match event {
                BreakpointsListEvent::Open(place) => cx.emit(DebugPanelEvent::Open(place.clone())),
                BreakpointsListEvent::Close => cx.emit(DebugPanelEvent::FocusEditor),
            }),
        ];
        Self {
            debugger: debugger.clone(),
            root,
            driver: None,
            panes: Panes::default(),
            stack: StackList {
                open: Default::default(),
                unfolded: Default::default(),
                at: None,
                scroll: Default::default(),
                focus: cx.focus_handle(),
            },
            values: ValueList {
                at: None,
                scroll: Default::default(),
                focus: cx.focus_handle(),
                add: field(tr("Add an expression… (↵)"), cx),
                edited: None,
            },
            breakpoints,
            console: ConsolePane {
                screen: None,
                written: Default::default(),
                session: None,
                explained: false,
                question: cx.new(|cx| {
                    let hint = tr("Evaluate an expression in the current frame… (↵)");
                    TextInput::new(hint, cx).code().borderless()
                }),
                asked: Default::default(),
                mine: Default::default(),
                closed: None,
                parts_scroll: Default::default(),
            },
            menu: None,
            exception: cx.new(|cx| {
                let mut line = TextInput::new("", cx).code().borderless();
                line.set_locked(true, cx);
                line
            }),
            words: None,
            height,
            resizing: false,
            width: Default::default(),
            share: SHARE,
            focus_handle: cx.focus_handle(),
            left_tabs: Default::default(),
            right_tabs: Default::default(),
            single_tabs: Default::default(),
            _subscriptions: subscriptions,
        }
    }

    pub(crate) fn set_root(&mut self, root: Option<PathBuf>) {
        self.root = root;
        // Its links are looked for in the project.
        self.console.screen = None;
    }

    pub(crate) fn set_driver(&mut self, driver: Option<AgentDriver>, cx: &mut Context<Self>) {
        if self.driver != driver {
            self.driver = driver;
            cx.notify();
        }
    }

    fn on_debugger_event(
        &mut self,
        _: Entity<Debugger>,
        event: &DebuggerEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            DebuggerEvent::Started => {
                self.panes.started();
                self.stack.open.clear();
                self.stack.at = None;
            }
            DebuggerEvent::Stood { .. } => {
                self.stack.at = None;
                self.stack.open.clear();
                self.show_call_in_front(cx);
            }
            // The threads the user has opened stay so.
            DebuggerEvent::Looked => {
                self.stack.at = None;
                self.show_call_in_front(cx);
            }
            DebuggerEvent::Printed => {
                // What is being built tells of itself in the console only.
                if self.shows(Pane::Console) || self.is_starting(cx) {
                    cx.notify();
                }
            }
            DebuggerEvent::Ended => {
                let session = self.debugger.read(cx).session();
                if session.is_some_and(|session| !session.console().lines().is_empty()) {
                    self.panes.ended();
                    cx.notify();
                }
            }
            DebuggerEvent::KeptChanged
            | DebuggerEvent::Moved
            | DebuggerEvent::Closed
            | DebuggerEvent::Again(..) => {}
        }
    }

    pub(in crate::debug::ui::panel) fn fit(&self) -> PanelFit {
        PanelFit::of(self.width.get(), self.driver.is_some())
    }

    /// Whether a part is on the screen, when the panel is.
    pub(in crate::debug::ui::panel) fn shows(&self, pane: Pane) -> bool {
        match self.fit().columns {
            true => self.panes.left == pane || self.panes.right == pane,
            false => self.panes.single == pane,
        }
    }

    /// Keyboard focus is in the panel.
    pub(crate) fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
    }

    /// The panel takes the keyboard: the calls while the program stands, else what there is.
    pub(crate) fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let part = self.parts(cx).into_iter().next();
        window.focus(part.as_ref().unwrap_or(&self.focus_handle));
        cx.notify();
    }

    /// What Tab goes through, in the order it is on the screen.
    pub(super) fn parts(&self, cx: &App) -> Vec<FocusHandle> {
        match self.fit().columns {
            true => [
                self.parts_of(self.panes.left, cx),
                self.parts_of(self.panes.right, cx),
            ]
            .concat(),
            false => self.parts_of(self.panes.single, cx),
        }
    }

    fn parts_of(&self, pane: Pane, cx: &App) -> Vec<FocusHandle> {
        let Some(session) = self.debugger.read(cx).session() else {
            return Vec::new();
        };
        match pane {
            Pane::Stack if session.looks_standing() => vec![self.stack.focus.clone()],
            Pane::Stack => Vec::new(),
            Pane::Breakpoints => vec![self.breakpoints.focus_handle(cx)],
            Pane::Values => vec![self.values.focus.clone(), self.values.add.focus_handle(cx)],
            // There is nobody to ask any more.
            Pane::Console if session.is_over() => Vec::new(),
            Pane::Console => vec![self.console.question.focus_handle(cx)],
        }
    }

    /// A click on the tab of a part. The console is opened to ask it something; the other parts
    /// take the keyboard only from the panel itself.
    pub(in crate::debug::ui::panel) fn choose(
        &mut self,
        pane: Pane,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let takes = pane == Pane::Console || self.contains_focus(window, cx);
        self.panes.choose(pane);
        cx.notify();
        if let Some(part) = self.parts_of(pane, cx).first().filter(|_| takes) {
            window.focus(part);
        }
    }

    pub(in crate::debug::ui::panel) fn next_part(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let parts = self.parts(cx);
        if parts.is_empty() {
            return;
        }
        let at = parts
            .iter()
            // The field for one more watch is in the list.
            .rposition(|part| part.contains_focused(window, cx));
        let next = match (at, back) {
            (Some(at), false) => (at + 1) % parts.len(),
            (Some(at), true) => (at + parts.len() - 1) % parts.len(),
            (None, false) => 0,
            (None, true) => parts.len() - 1,
        };
        window.focus(&parts[next]);
        if parts[next] == self.values.focus {
            self.enter_values(cx);
        }
        cx.notify();
    }
}
