use gpui::prelude::*;
use gpui::{
    AnyElement, AnyView, App, Context, Div, DragMoveEvent, StyleRefinement, Window, div, px,
};

use crate::base::components as ui;
use crate::base::theme::Theme;
use crate::frame::notifications_panel;
use crate::git::window as git_window;
use crate::terminal::actions;
use crate::workspace::Workspace;
use crate::workspace::islands::{BottomTool, IslandLook, LeftTool, RightTool, Side, island_slot};

impl Workspace {
    /// A tool of the left island. The tree is a cached view (see the editor's tab in `render`):
    /// its root style is the panel's own (`FileTreePanel::render`) — but not while it glides or
    /// fades, which the cache wouldn't see. A plugin's window is one too: a frame of something
    /// playing in the tab beside it (FluxGram part 4: a GIF, a sticker) doesn't lay out its list
    /// again (2026-11-18: ~40 % of such a frame).
    pub(in crate::workspace) fn render_left_tool(
        &self,
        tool: LeftTool,
        cached: bool,
        cx: &App,
    ) -> Option<AnyElement> {
        match tool {
            LeftTool::Console => Some(
                div()
                    .flex_none()
                    .w(px(self.left_width.get()))
                    .h_full()
                    .child(self.claude_console.clone())
                    .into_any_element(),
            ),
            // A plugin's window takes the island's width (the tree's and the commit window's); its
            // root fills it (`PluginView::render`, the left island's chrome).
            LeftTool::Plugin(key) => self.plugin_tool_view(key, cx).map(|view| {
                let island = div().flex_none().w(px(self.left_width.get())).h_full();
                if !cached {
                    return island.child(view).into_any_element();
                }
                island
                    .child(AnyView::from(view).cached(StyleRefinement::default().size_full()))
                    .into_any_element()
            }),
            LeftTool::Commit => self.commit_panel.as_ref().map(|handle| {
                // The "Changes" window has the panel: its place here stays empty.
                if handle.panel.read(cx).in_window() {
                    let width = px(self.left_width.get());
                    return div().flex_none().w(width).h_full().into_any_element();
                }
                handle.panel.clone().into_any_element()
            }),
            LeftTool::Tree => self.tree_panel().map(|panel| {
                if !cached {
                    return panel.into_any_element();
                }
                AnyView::from(panel)
                    .cached(
                        StyleRefinement::default()
                            .relative()
                            .flex_none()
                            .w(px(self.left_width.get()))
                            .h_full(),
                    )
                    .into_any_element()
            }),
        }
    }

    /// What the island under the editor shows: the Problems panel over the debug panel over the
    /// run panel over the Git window over the terminals.
    pub(in crate::workspace) fn bottom_tool(&self) -> Option<BottomTool> {
        if self.problems_open {
            Some(BottomTool::Problems)
        } else if self.debug.open {
            Some(BottomTool::Debug)
        } else if self.run.open {
            Some(BottomTool::Run)
        } else if self.git_open && self.git_window.is_some() {
            Some(BottomTool::Git)
        } else {
            self.terminal_open.then_some(BottomTool::Terminal)
        }
    }

    /// The island under the editor shows `tool`: what is over it goes, what is under it waits.
    pub(in crate::workspace) fn open_bottom(&mut self, tool: BottomTool) {
        self.problems_open = tool == BottomTool::Problems;
        match tool {
            BottomTool::Problems => {}
            BottomTool::Debug => self.debug.open = true,
            BottomTool::Run => {
                self.debug.open = false;
                self.run.open = true;
            }
            BottomTool::Git => {
                self.debug.open = false;
                self.run.open = false;
                self.git_open = true;
            }
            BottomTool::Terminal => {
                self.debug.open = false;
                self.run.open = false;
                self.git_open = false;
                self.terminal_open = true;
            }
        }
    }

    /// A tool window of the island under the editor: a cached view, as the left island's
    /// (`render_left_tool`) — a frame of something playing in a tab (FluxGram part 5: a sticker,
    /// a GIF) doesn't lay the terminals or the Git window out again; their own changes notify
    /// them. Its root is the panel's (`h(height)`, the island's width), `cached` — the island's
    /// height; none while it glides or fades, which the cache wouldn't see.
    pub(in crate::workspace) fn render_bottom_tool(
        &self,
        tool: BottomTool,
        cached: Option<f32>,
    ) -> Option<AnyElement> {
        let view: AnyView = match tool {
            BottomTool::Problems => self.problems.clone().into(),
            BottomTool::Debug => self.debug.panel.clone().into(),
            BottomTool::Run => self.run.panel.clone().into(),
            BottomTool::Git => self.git_window.as_ref()?.window.clone().into(),
            BottomTool::Terminal => self.terminal_panel.clone().into(),
        };
        Some(match cached {
            Some(height) => view
                .cached(StyleRefinement::default().w_full().h(px(height)))
                .into_any_element(),
            None => view.into_any_element(),
        })
    }

    /// A tool window of the island on the right: a cached view as the bottom island's; its root
    /// is the panel's (`w(right width)`, full height); `cached` — not while it glides or fades.
    pub(in crate::workspace) fn render_right_tool(
        &self,
        tool: RightTool,
        cached: bool,
        cx: &App,
    ) -> AnyElement {
        let view: Option<AnyView> = match tool {
            RightTool::Plugin(key) => self.plugin_tool_view(key, cx).map(AnyView::from),
        };
        match view {
            Some(view) if cached => view
                .cached(
                    StyleRefinement::default()
                        .flex_none()
                        .w(px(self.right_width.get()))
                        .h_full(),
                )
                .into_any_element(),
            Some(view) => view.into_any_element(),
            None => div().into_any_element(),
        }
    }
}

impl Workspace {
    /// The left island: the tree, the commit window, the console, or a plugin's tool window.
    pub(in crate::workspace) fn render_left_island(
        &mut self,
        look: IslandLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let IslandLook {
            ui,
            style,
            flat,
            gap,
            line,
            border,
        } = look;
        let left_tool = self.left_tool();
        self.last_left = left_tool.or(self.last_left);
        self.left_resizing &= cx.has_active_drag();
        self.left_glide.frame(left_tool, window).and_then(|frame| {
            let animating = frame.open < 1. || frame.replaced.is_some();
            let tool = self.render_left_tool(frame.tool, !animating, cx)?;
            let tool = if matches!(frame.tool, LeftTool::Console | LeftTool::Plugin(_)) {
                let center = ui::resize_handle_center(style);
                div()
                    .relative()
                    .flex_none()
                    .w(px(self.left_width.get()))
                    .h_full()
                    .on_drag_move(cx.listener(
                        move |this, event: &DragMoveEvent<ui::DraggedLeftIslandEdge>, _, cx| {
                            let width = f32::from(event.event.position.x - event.bounds.left());
                            this.left_width.set(width - center);
                            this.left_resizing = true;
                            cx.notify();
                        },
                    ))
                    .child(tool)
                    .child(ui::left_island_resize_handle(
                        "left-tool-resize",
                        self.left_resizing,
                        center,
                        ui,
                    ))
                    .into_any_element()
            } else {
                tool
            };
            let replaced = frame.replaced.and_then(|(old, progress)| {
                Some((self.render_left_tool(old, false, cx)?, progress))
            });
            let island = ui::island(ui, style)
                .flex_none()
                .h_full()
                .when(flat, |tree| tree.border_r_1().border_color(line));
            let full = self.left_width.get() + border;
            let slot = island_slot(Side::Left, frame.open, full, gap, island, tool, replaced);
            Some(if frame.leaving {
                crate::base::motion::inert(slot).into_any_element()
            } else {
                slot
            })
        })
    }

    /// The editor island and, under it, the Problems panel, the Git window or the terminals; the tree stays
    /// full height. A panel terminal can move to the editor area: the command is offered inside
    /// the panel.
    pub(in crate::workspace) fn render_bottom_island(
        &mut self,
        look: IslandLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let IslandLook {
            ui,
            style,
            flat,
            gap,
            line,
            border,
        } = look;
        let bottom_tool = self.bottom_tool();
        self.bottom_glide
            .frame(bottom_tool, window)
            .and_then(|frame| {
                let window_height = f32::from(window.viewport_size().height);
                let max = match frame.tool {
                    BottomTool::Debug => ui::BottomIslandHeight::most_beside_code(window_height),
                    _ => window_height * ui::BottomIslandHeight::MAX_SHARE,
                };
                let height = self.bottom_height.get_within(max);
                let animating = frame.open < 1. || frame.replaced.is_some();
                let tool = self.render_bottom_tool(frame.tool, (!animating).then_some(height))?;
                let replaced = frame.replaced.and_then(|(old, progress)| {
                    Some((self.render_bottom_tool(old, None)?, progress))
                });
                // The theme's background of the terminal, which may differ from the code's.
                let background = match frame.tool {
                    BottomTool::Terminal | BottomTool::Run => Theme::get(cx).terminal.background,
                    BottomTool::Problems | BottomTool::Debug => ui.editor,
                    // The commits and the diffs lay the code's background themselves.
                    BottomTool::Git => ui.island,
                };
                let island = ui::island(ui, style)
                    .bg(background)
                    .flex_none()
                    .when(flat, |island| island.border_t_1().border_color(line))
                    .on_action(
                        cx.listener(|this, _: &git_window::MoveToEditor, window, cx| {
                            this.move_log_tab_to_editor(window, cx)
                        }),
                    )
                    .on_action(cx.listener(|this, _: &actions::MoveToEditor, window, cx| {
                        this.move_to_editor(window, cx)
                    }));
                let full = height + border;
                let slot = island_slot(Side::Bottom, frame.open, full, gap, island, tool, replaced);
                Some(if frame.leaving {
                    crate::base::motion::inert(slot).into_any_element()
                } else {
                    slot
                })
            })
    }

    /// The island on the right: a tool window (Notifications, a plugin's), full height like the
    /// tree.
    pub(in crate::workspace) fn render_right_island(
        &mut self,
        look: IslandLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let IslandLook {
            ui,
            style,
            flat,
            gap,
            line,
            border,
        } = look;
        self.right_glide
            .frame(self.right_tool, window)
            .map(|frame| {
                let animating = frame.open < 1. || frame.replaced.is_some();
                let tool = self.render_right_tool(frame.tool, !animating, cx);
                let replaced = frame
                    .replaced
                    .map(|(old, progress)| (self.render_right_tool(old, false, cx), progress));
                let island = ui::island(ui, style)
                    .flex_none()
                    .h_full()
                    .when(flat, |island| island.border_l_1().border_color(line))
                    .on_action(
                        cx.listener(|this, _: &notifications_panel::Hide, window, cx| {
                            this.hide_right(window, cx)
                        }),
                    )
                    .on_action(cx.listener(
                        |this, _: &notifications_panel::FocusEditor, window, cx| {
                            this.focus_active(window, cx)
                        },
                    ))
                    .on_action(cx.listener(
                        |this, _: &notifications_panel::OpenSettings, window, cx| {
                            crate::frame::settings_view::open(
                                this,
                                crate::frame::settings_view::Section::Notifications,
                                window,
                                cx,
                            )
                        },
                    ));
                let full = self.right_width.get() + border;
                let slot = island_slot(Side::Right, frame.open, full, gap, island, tool, replaced);
                if frame.leaving {
                    crate::base::motion::inert(slot).into_any_element()
                } else {
                    slot
                }
            })
    }

    /// The islands, or Automations over the whole of their place, cross-fading when they switch:
    /// the islands' layer (`tree`, `main`, `right`) and the Automations layer.
    pub(in crate::workspace) fn render_layers(
        &mut self,
        tree: Option<AnyElement>,
        main: Div,
        right: Option<AnyElement>,
        look: IslandLook,
        window: &mut Window,
    ) -> (Option<AnyElement>, Option<AnyElement>) {
        let IslandLook { gap, .. } = look;
        let flows_visibility = self.flows_visibility();
        let switching_flows = self.flows_transition.is_some_and(|(since, _)| {
            crate::base::motion::running(since, crate::base::motion::FADE)
        });
        if switching_flows {
            window.request_animation_frame();
        } else {
            self.flows_transition = None;
        }
        let workspace_islands = (!self.flows_open || switching_flows).then(|| {
            let layer = div()
                .absolute()
                .inset_0()
                .flex()
                .gap(px(gap))
                .opacity(1. - flows_visibility)
                .children(tree)
                .child(main)
                .children(right);
            if self.flows_open {
                crate::base::motion::inert(layer).into_any_element()
            } else {
                layer.into_any_element()
            }
        });
        let flows_island = (self.flows_open || switching_flows).then(|| {
            // The view brings its own islands.
            let layer = div().absolute().inset_0().children(self.flows_view.clone());
            let layer = crate::base::motion::Appear::fade()
                .scale(0.985)
                .style(layer, flows_visibility);
            if self.flows_open {
                layer.into_any_element()
            } else {
                crate::base::motion::inert(layer).into_any_element()
            }
        });
        (workspace_islands, flows_island)
    }
}
