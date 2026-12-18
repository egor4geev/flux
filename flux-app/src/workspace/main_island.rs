use std::time::Instant;

use gpui::{AnyElement, AnyView, Context, Div, StyleRefinement, Window, div, prelude::*};

use super::{IslandLook, TabItem, Workspace};
use crate::frame::start_screen::{self, StartScreen};
use crate::git::window::DraggedLogTab;
use crate::terminal::api::DraggedTerminal;
use crate::{base::components as ui, git::window as git_window, terminal::actions};

impl Workspace {
    pub(super) fn render_start(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Shortcut hints are looked up along the focus path of the last drawn frame. When the start
        // screen appears (the last tab closed), that frame didn't have it, and the hints would stay
        // empty until something else redraws the window: draw it once more. Callbacks for the next
        // frame run before that frame is drawn, so this is scheduled from the drawing itself.
        if !self.start_drawn {
            self.start_drawn = true;
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        // No tab strip meanwhile: the next tabs pop in.
        self.tab_strip.clear();
        let branch = self.git.read(cx).branch_label(None);
        let screen = StartScreen {
            root: self.root.as_deref(),
            branch: branch.as_ref().map(|branch| branch.as_ref()),
            recent: &self.recent,
            notice: self.notice.as_ref(),
            loading: self.loading > 0,
        };
        div()
            .flex_1()
            .min_h_0()
            .child(start_screen::render(screen, cx))
    }

    /// The editor island: the active tab — its strip, the banners, the find bar and the item —
    /// or the start screen.
    pub(super) fn render_main_island(
        &mut self,
        look: IslandLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let IslandLook { ui, style, .. } = look;
        // The island clips what doesn't fit (the start screen above an open terminal panel);
        // popups are deferred and escape it.
        let main = ui::island(ui, style)
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_col();
        // A terminal tab dragged from the panel can be dropped anywhere in the editor area; on the
        // tab strip, it lands where the marker shows.
        let drop_terminal = cx.listener(|this, dragged: &DraggedTerminal, window, cx| {
            // A tab of the editor area dropped back onto it stays where it is.
            if this.index_of_terminal(&dragged.group).is_none() {
                this.move_terminal_to_editor(dragged.group.clone(), None, window, cx)
            }
        });
        let drop_log = cx.listener(|this, dragged: &DraggedLogTab, window, cx| {
            if this.index_of_log(&dragged.view).is_none() {
                this.move_log_to_editor(dragged.view.clone(), None, window, cx)
            }
        });
        let body = move |content: AnyElement| {
            div()
                .flex_1()
                .min_h_0()
                .on_drop(drop_terminal)
                .on_drop(drop_log)
                .child(content)
        };
        match self.active_item() {
            Some(item) => main.child(self.render_tab_area(item, body, window, cx)),
            None => main.child(body(self.render_start(window, cx).into_any_element())),
        }
    }

    /// The active tab: the tab strip, a plugin's banner, the SVG bar, the find bar and the item;
    /// after the start screen, the area fades in.
    fn render_tab_area(
        &mut self,
        item: TabItem,
        body: impl FnOnce(AnyElement) -> Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        // The first tab in place of the start screen: the editor area fades in.
        if std::mem::take(&mut self.start_drawn) && crate::base::motion::enabled() {
            self.fade_in = Some(Instant::now());
        }
        let fade = self
            .fade_in
            .map(|since| crate::base::motion::animate(since, crate::base::motion::FADE, window))
            .filter(|fade| *fade < 1.);
        if fade.is_none() {
            self.fade_in = None;
        }
        self.retry_tab_scroll(window, cx);
        let content = Self::tab_content(&item, fade.is_some());
        // A file Flux has no language for, while the catalog has one: the banner of a
        // plugin to install, as JetBrains IDEs suggest one (stage 8.3).
        let suggestion = item
            .editor()
            .cloned()
            .and_then(|editor| crate::plugins::suggestions::banner(self, &editor, window, cx));
        let svg_bar = item.editor().and_then(|editor| self.svg_bar(editor, cx));
        let area = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .when_some(fade, |area, fade| area.opacity(fade));
        area.child(self.render_tab_bar(window, cx))
            .children(suggestion)
            .children(svg_bar)
            // The find bar slides away after it closed, taking no input.
            .when(
                item.editor().is_some() && self.find_bar.read(cx).is_shown(),
                |main| match self.find_bar.read(cx).is_open() {
                    true => main.child(self.find_bar.clone()),
                    false => main.child(crate::base::motion::inert(self.find_bar.clone())),
                },
            )
            .child(body(
                div()
                    .size_full()
                    .pt_1p5()
                    .pb_2()
                    // Only a terminal of the editor area can move to the panel: the command
                    // is offered there.
                    .when(item.log().is_some(), |area| {
                        area.on_action(cx.listener(
                            |this, _: &git_window::MoveToPanel, window, cx| {
                                if let Some(view) =
                                    this.active_item().and_then(|item| item.log().cloned())
                                {
                                    this.move_log_to_panel(view, None, window, cx)
                                }
                            },
                        ))
                    })
                    .when(item.terminal().is_some(), |area| {
                        area.on_action(cx.listener(|this, _: &actions::MoveToPanel, window, cx| {
                            this.move_to_panel(window, cx)
                        }))
                    })
                    .child(content)
                    .into_any_element(),
            ))
    }

    /// What a tab shows; `fading` — the area fades in.
    fn tab_content(item: &TabItem, fading: bool) -> AnyElement {
        match item {
            // Fading in, drawn anew each frame: a cached view keeps the opacity it was
            // painted with.
            TabItem::Editor(editor) if fading => editor.clone().into_any_element(),
            // A cached view: drawn again only when notified, so that a frame for something
            // else (a working session's pulse, streamed text) doesn't lay the editor out
            // again (2026-10-16: ~18 % of such a frame).
            TabItem::Editor(editor) => AnyView::from(editor.clone())
                .cached(StyleRefinement::default().size_full())
                .into_any_element(),
            TabItem::Terminal(group) => group.clone().into_any_element(),
            TabItem::Diff(view) => view.clone().into_any_element(),
            TabItem::Merge(view) => view.clone().into_any_element(),
            TabItem::Log(view) => view.clone().into_any_element(),
            TabItem::Claude(chat) => chat.clone().into_any_element(),
            TabItem::Image(view) => view.clone().into_any_element(),
            TabItem::Plugin(_, view) => view.clone().into_any_element(),
        }
    }
}
