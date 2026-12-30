use flux_term::{CursorShape, TermSize};
use gpui::{
    App, BorderStyle, Bounds, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    Hsla, InspectorElementId, IntoElement, LayoutId, Pixels, Style, Window, fill, outline, point,
    px, relative, size,
};

use crate::ui::element::{
    Composition, CursorGlyph, Decoration, DecorationKind, Metrics, PrepaintState, TerminalElement,
    TerminalLayout, cell_at, cell_backgrounds, link_underline, match_quads, paint_decoration,
    scroll_thumb, selection_quads, shape, styled_font, text_decorations, text_runs,
};
use crate::ui::view::TerminalView;
use flux_base::theme::{Theme, UiColors};

impl TerminalElement {
    pub fn new(view: Entity<TerminalView>) -> Self {
        Self { view }
    }
}

impl IntoElement for TerminalElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for TerminalElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PrepaintState {
        let theme = Theme::get(cx);
        let ui = theme.ui;
        let colors = theme.terminal;
        let metrics = Metrics::new(window);

        let columns = ((bounds.size.width / metrics.cell_width).floor() as usize).max(2);
        let rows = ((bounds.size.height / metrics.line_height).floor() as usize).max(1);
        let view = self.view.read(cx);
        view.terminal.resize(TermSize {
            columns: columns.min(u16::MAX as usize) as u16,
            rows: rows.min(u16::MAX as usize) as u16,
            cell_width: f32::from(metrics.cell_width).round() as u16,
            cell_height: f32::from(metrics.line_height).round() as u16,
        });
        let content = view.terminal.content();
        let focused = view.focus_handle.is_focused(window) && window.is_window_active();
        // While a composition is shown and after the shell exited, there is no cursor.
        let cursor = content
            .cursor
            .filter(|_| view.exited.is_none() && view.marked_text.is_none());

        let layout = TerminalLayout {
            origin: bounds.origin,
            cell_width: metrics.cell_width,
            line_height: metrics.line_height,
            columns: content.columns,
            rows: content.rows,
            display_offset: content.display_offset,
            cursor: content.cursor.map(|cursor| (cursor.row, cursor.column)),
            mode: content.mode,
        };

        // A solid block cursor is drawn over its cell, and the cell's text over it in the
        // background color: that cell is left out of the regular text runs.
        let solid_block = cursor
            .filter(|cursor| focused && view.cursor_visible && cursor.shape == CursorShape::Block);
        let block_cell = solid_block.map(|cursor| (cursor.row, cursor.column));

        let mut backgrounds = Vec::new();
        cell_backgrounds(&content, &layout, &mut backgrounds);
        selection_quads(&content, &layout, ui.selection, &mut backgrounds);
        let search = &view.search;
        match_quads(
            &content,
            &layout,
            &search.matches,
            search.active,
            (ui.search_match, ui.search_match_active),
            &mut backgrounds,
        );

        let runs = text_runs(&content, &layout, &metrics, block_cell, window);
        let mut decorations = text_decorations(&content, &layout, &metrics);
        if let Some(link) = &view.links.hovered {
            link_underline(
                &content,
                &layout,
                &metrics,
                link.start,
                link.end,
                ui.accent_text,
                &mut decorations,
            );
        }

        let cursor_color: Hsla = colors.cursor;
        let cursor_quad = cursor.and_then(|cursor| {
            let width = if cursor.wide { 2 } else { 1 };
            let cell = layout.cell_bounds(cursor.row, cursor.column, width);
            if !focused {
                return Some(outline(
                    cell,
                    UiColors::tint(cursor_color, 0.8),
                    BorderStyle::Solid,
                ));
            }
            if !view.cursor_visible {
                return None;
            }
            Some(match cursor.shape {
                CursorShape::Block => fill(cell, cursor_color),
                CursorShape::Beam => fill(
                    Bounds::new(cell.origin, size(px(2.), cell.size.height)),
                    cursor_color,
                ),
                CursorShape::Underline => fill(
                    Bounds::new(
                        point(cell.left(), cell.bottom() - px(2.)),
                        size(cell.size.width, px(2.)),
                    ),
                    cursor_color,
                ),
            })
        });
        let cursor_glyph = solid_block.and_then(|cursor| {
            let cell = cell_at(&content, cursor.row, cursor.column)?;
            if cell.c == ' ' && cell.zerowidth.is_none() {
                return None;
            }
            let text: String = std::iter::once(cell.c)
                .chain(cell.zerowidth.iter().flatten().copied())
                .collect();
            let style = styled_font(&metrics.font, cell.flags.bold, cell.flags.italic);
            let line = shape(window, text, &style, colors.background, &metrics);
            let origin = layout.cell_bounds(cursor.row, cursor.column, 1).origin;
            Some(CursorGlyph { origin, line })
        });

        let composition = view.marked_text.as_ref().and_then(|text| {
            let (row, column) = layout.cursor?;
            let line = shape(
                window,
                text.clone(),
                &metrics.font,
                colors.foreground,
                &metrics,
            );
            let cells = (line.width / metrics.cell_width).ceil().max(1.) as usize;
            let cell = layout.cell_bounds(row, column, cells);
            let underline = Decoration {
                origin: point(cell.left(), cell.top() + metrics.underline),
                width: line.width,
                color: colors.foreground,
                kind: DecorationKind::Line,
            };
            Some(Composition {
                backdrop: fill(cell, UiColors::tint(colors.background, 1.)),
                origin: cell.origin,
                line,
                underline,
            })
        });

        let scroll_thumb = scroll_thumb(&content, bounds, ui.foreground);

        PrepaintState {
            layout,
            backgrounds,
            runs,
            decorations,
            cursor: cursor_quad,
            cursor_glyph,
            composition,
            scroll_thumb,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // A shown text takes no typing: the keys are its owner's.
        let view = self.view.read(cx);
        if !view.terminal.is_display() {
            let focus_handle = view.focus_handle.clone();
            window.handle_input(
                &focus_handle,
                ElementInputHandler::new(bounds, self.view.clone()),
                cx,
            );
        }
        let line_height = state.layout.line_height;
        for quad in state.backgrounds.drain(..) {
            window.paint_quad(quad);
        }
        for (origin, line) in &state.runs {
            line.paint(*origin, line_height, window, cx).ok();
        }
        for decoration in &state.decorations {
            paint_decoration(decoration, window);
        }
        if let Some(cursor) = state.cursor.take() {
            window.paint_quad(cursor);
        }
        if let Some(glyph) = &state.cursor_glyph {
            glyph.line.paint(glyph.origin, line_height, window, cx).ok();
        }
        if let Some(composition) = state.composition.take() {
            window.paint_quad(composition.backdrop);
            composition
                .line
                .paint(composition.origin, line_height, window, cx)
                .ok();
            paint_decoration(&composition.underline, window);
        }
        if let Some(thumb) = state.scroll_thumb.take() {
            window.paint_quad(thumb);
        }
        let layout = state.layout;
        self.view.update(cx, |view, _| view.layout = Some(layout));
    }
}
