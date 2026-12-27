use std::time::Instant;

use gpui::{
    AnyElement, AnyView, Context, Div, MouseDownEvent, StyleRefinement, Window, div, prelude::*,
};

use super::areas::DropZone;
use super::{IslandLook, TabArea, TabItem, Workspace};
use crate::editor::element::Shown;
use crate::{base::components as ui, editor, git::window as git_window, terminal::actions};

impl Workspace {
    /// The editor area: an island for each open area of tabs, side by side — its strip, the
    /// banners, the find bar and the tab in sight — or the start screen.
    pub(super) fn render_main_island(
        &mut self,
        look: IslandLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        #[cfg(feature = "scenario")]
        if let Some(gallery) = crate::app::scenario::active_gallery(cx) {
            return ui::island(look.ui, look.style)
                .bg(look.ui.editor)
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(gallery);
        }
        let drawn = self.lay_out_areas(&look, window, cx);
        self.sync_areas_in_sight(cx);
        self.follow_focus(window, cx);
        self.return_to_chat(window, cx);
        let fade = self.first_tab_fade(window);
        let mut islands: Vec<Div> = Vec::with_capacity(drawn.len());
        for area in &drawn {
            let island = self.render_area(*area, drawn.len(), fade, look, window, cx);
            islands.push(island);
        }
        let main = match (islands.len(), islands.pop()) {
            (1, Some(island)) => island,
            (_, last) => {
                islands.extend(last);
                self.area_row(&drawn, islands, &look, cx)
            }
        };
        main.child(self.measure_areas(&look, cx))
    }

    /// The first tab in place of the start screen: the editor area fades in. How far it is; none
    /// once it is there.
    fn first_tab_fade(&mut self, window: &mut Window) -> Option<f32> {
        if self.tabs.is_empty() {
            return None;
        }
        if std::mem::take(&mut self.home.drawn) && crate::base::motion::enabled() {
            self.fade_in = Some(Instant::now());
        }
        let fade = self
            .fade_in
            .map(|since| crate::base::motion::animate(since, crate::base::motion::FADE, window))
            .filter(|fade| *fade < 1.);
        if fade.is_none() {
            self.fade_in = None;
        }
        fade
    }

    /// One area, one of `count` in sight.
    fn render_area(
        &mut self,
        area: TabArea,
        count: usize,
        fade: Option<f32>,
        look: IslandLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let IslandLook { ui, style, .. } = look;
        // The island clips what doesn't fit (the start screen above an open terminal panel);
        // popups are deferred and escape it.
        let island = ui::island(ui, style)
            .bg(ui.editor)
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_col();
        let island = Self::leave_panes(island, cx);
        let shown = match count {
            1 => self.active_item(),
            _ => self
                .areas
                .shown_in(&self.tab_places(), area)
                .map(|index| self.tabs[index].item.clone()),
        };
        let highlight = self.drop_highlight(area, cx);
        // A tab, or a file of the tree, dragged over the content joins the area or, at the edge,
        // makes a new one; on the tab strip, it lands where the marker shows. A click in the
        // content brings the keyboard to the area.
        let content = Self::follow_drags(div(), DropZone::Content(area), cx)
            .relative()
            .flex_1()
            .min_h_0()
            .when(count > 1, |content| {
                content.capture_any_mouse_down(cx.listener(
                    move |this, _: &MouseDownEvent, window, cx| {
                        this.enter_area(area, true, window, cx)
                    },
                ))
            });
        match shown {
            Some(item) => island.child(self.render_tab_area(
                area,
                item,
                fade,
                |item| content.child(item).children(highlight),
                window,
                cx,
            )),
            None => {
                let screen = match self.tabs.is_empty() {
                    true => self.render_empty_editor(window, cx),
                    false => self.render_empty_center(window, cx),
                };
                island.child(content.child(screen).children(highlight))
            }
        }
    }

    /// The tab in sight in an area: the tab strip, the path to its file, a plugin's banner, the word of
    /// a stopped language server, the find bar and the item; after the start screen, the area fades
    /// in.
    fn render_tab_area(
        &mut self,
        area: TabArea,
        item: TabItem,
        fade: Option<f32>,
        content: impl FnOnce(AnyElement) -> Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.retry_tab_scroll(area, window, cx);
        // A file Flux has no language for, while the catalog has one: the banner of a
        // plugin to install, as JetBrains IDEs suggest one (stage 8.3).
        let suggestion = item.editor().cloned().and_then(|editor| {
            crate::plugins::suggestions::banner(&self.plugins, &editor, window, cx)
        });
        let stopped = item
            .editor()
            .and_then(|editor| editor::lsp::stopped_strip(self.lsp.read(cx), editor, cx));
        let switch = self.view_switch(area, &item, cx);
        let path_bar = self.path_bar(area, &item, switch, window, cx);
        // The find bar is the active tab's; it slides away after it closed, taking no input.
        let active = self.areas.folded() || area == self.areas.focused();
        let find_bar = (active && item.editor().is_some() && self.find_bar.read(cx).is_shown())
            .then(|| match self.find_bar.read(cx).is_open() {
                true => self.find_bar.clone().into_any_element(),
                false => crate::base::motion::inert(self.find_bar.clone()).into_any_element(),
            });
        let shown = Self::tab_content(&item, fade.is_some());
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .when_some(fade, |area, fade| area.opacity(fade))
            .child(self.render_tab_bar(area, window, cx))
            .children(path_bar)
            .children(suggestion)
            .children(stopped)
            .children(find_bar)
            .child(content(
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
                    .child(shown)
                    .into_any_element(),
            ))
    }

    /// What a tab shows; `fading` — the area fades in.
    fn tab_content(item: &TabItem, fading: bool) -> AnyElement {
        match item {
            TabItem::Editor(editor) => {
                let view = match fading {
                    // Fading in, drawn anew each frame: a cached view keeps the opacity it was
                    // painted with.
                    true => editor.clone().into_any_element(),
                    // A cached view: drawn again only when notified, so that a frame for something
                    // else (a working session's pulse, streamed text) doesn't lay the editor out
                    // again (2026-10-16: ~18 % of such a frame).
                    false => AnyView::from(editor.clone())
                        .cached(StyleRefinement::default().size_full())
                        .into_any_element(),
                };
                // The file's own view: its diff beside it has another one.
                Shown::new(editor.clone(), None, view).into_any_element()
            }
            TabItem::Terminal(group) => group.clone().into_any_element(),
            TabItem::Diff(view) => view.clone().into_any_element(),
            TabItem::Log(view) => view.clone().into_any_element(),
            TabItem::Agent(chat) => chat.clone().into_any_element(),
            TabItem::Image(view) => view.clone().into_any_element(),
            TabItem::Plugin(_, view) => view.clone().into_any_element(),
        }
    }
}
