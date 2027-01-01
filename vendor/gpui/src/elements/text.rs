use crate::{
    ActiveTooltip, AnyView, App, Bounds, DispatchPhase, Element, ElementId, Font, GlobalElementId,
    HighlightStyle, Hitbox, HitboxBehavior, InspectorElementId, IntoElement, LayoutId, LineWrapper,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Size, TextOverflow,
    TextRun, TextStyle, TooltipId, WhiteSpace, Window, WrapBoundary, WrappedLine,
    WrappedLineLayout, px, register_tooltip_mouse_handlers, set_tooltip_on_window,
    update_runs_after_truncation,
};
use anyhow::Context as _;
use smallvec::SmallVec;
use std::{
    cell::{Cell, RefCell},
    mem,
    ops::Range,
    rc::Rc,
    sync::Arc,
};
use util::ResultExt;

impl Element for &'static str {
    type RequestLayoutState = TextLayout;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut state = TextLayout::default();
        let layout_id = state.layout(SharedString::from(*self), None, window, cx);
        (layout_id, state)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        text_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        text_layout.prepaint(bounds, self, window, cx)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        text_layout: &mut TextLayout,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        text_layout.paint(self, window, cx)
    }
}

impl IntoElement for &'static str {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl IntoElement for String {
    type Element = SharedString;

    fn into_element(self) -> Self::Element {
        self.into()
    }
}

impl Element for SharedString {
    type RequestLayoutState = TextLayout;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut state = TextLayout::default();
        let layout_id = state.layout(self.clone(), None, window, cx);
        (layout_id, state)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        text_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        text_layout.prepaint(bounds, self.as_ref(), window, cx)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        text_layout: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        text_layout.paint(self.as_ref(), window, cx)
    }
}

impl IntoElement for SharedString {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

/// Renders text with runs of different styles.
///
/// Callers are responsible for setting the correct style for each run.
/// For text with a uniform style, you can usually avoid calling this constructor
/// and just pass text directly.
pub struct StyledText {
    text: SharedString,
    runs: Option<Vec<TextRun>>,
    delayed_highlights: Option<Vec<(Range<usize>, HighlightStyle)>>,
    layout: TextLayout,
}

impl StyledText {
    /// Construct a new styled text element from the given string.
    pub fn new(text: impl Into<SharedString>) -> Self {
        StyledText {
            text: text.into(),
            runs: None,
            delayed_highlights: None,
            layout: TextLayout::default(),
        }
    }

    /// Get the layout for this element. This can be used to map indices to pixels and vice versa.
    pub fn layout(&self) -> &TextLayout {
        &self.layout
    }

    /// Set the styling attributes for the given text, as well as
    /// as any ranges of text that have had their style customized.
    pub fn with_default_highlights(
        mut self,
        default_style: &TextStyle,
        highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> Self {
        debug_assert!(
            self.delayed_highlights.is_none(),
            "Can't use `with_default_highlights` and `with_highlights`"
        );
        let runs = Self::compute_runs(&self.text, default_style, highlights);
        self.with_runs(runs)
    }

    /// Set the styling attributes for the given text, as well as
    /// as any ranges of text that have had their style customized.
    pub fn with_highlights(
        mut self,
        highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> Self {
        debug_assert!(
            self.runs.is_none(),
            "Can't use `with_highlights` and `with_default_highlights`"
        );
        self.delayed_highlights = Some(
            highlights
                .into_iter()
                .inspect(|(run, _)| {
                    debug_assert!(self.text.is_char_boundary(run.start));
                    debug_assert!(self.text.is_char_boundary(run.end));
                })
                .collect::<Vec<_>>(),
        );
        self
    }

    fn compute_runs(
        text: &str,
        default_style: &TextStyle,
        highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> Vec<TextRun> {
        let mut runs = Vec::new();
        let mut ix = 0;
        for (range, highlight) in highlights {
            if ix < range.start {
                debug_assert!(text.is_char_boundary(range.start));
                runs.push(default_style.clone().to_run(range.start - ix));
            }
            debug_assert!(text.is_char_boundary(range.end));
            runs.push(
                default_style
                    .clone()
                    .highlight(highlight)
                    .to_run(range.len()),
            );
            ix = range.end;
        }
        if ix < text.len() {
            runs.push(default_style.to_run(text.len() - ix));
        }
        runs
    }

    /// Set the text runs for this piece of text.
    pub fn with_runs(mut self, runs: Vec<TextRun>) -> Self {
        let mut text = &**self.text;
        for run in &runs {
            text = text.get(run.len..).expect("invalid text run");
        }
        assert!(text.is_empty(), "invalid text run");
        self.runs = Some(runs);
        self
    }
}

impl Element for StyledText {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let runs = self.runs.take().or_else(|| {
            self.delayed_highlights.take().map(|delayed_highlights| {
                Self::compute_runs(&self.text, &window.text_style(), delayed_highlights)
            })
        });

        let layout_id = self.layout.layout(self.text.clone(), runs, window, cx);
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.layout.prepaint(bounds, &self.text, window, cx)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.layout.paint(&self.text, window, cx)
    }
}

impl IntoElement for StyledText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

/// The Layout for TextElement. This can be used to map indices to pixels and vice versa.
#[derive(Default, Clone)]
pub struct TextLayout(Rc<RefCell<Option<TextLayoutInner>>>);

struct TextLayoutInner {
    len: usize,
    lines: SmallVec<[WrappedLine; 1]>,
    line_height: Pixels,
    wrap_width: Option<Pixels>,
    /// Flux patch: the width a `text_overflow` text was truncated to. A measurement at another
    /// width truncates it again — taffy's first call may offer no room at all (a quote cut down
    /// to "…" for the whole frame).
    truncate_width: Option<Pixels>,
    size: Option<Size<Pixels>>,
    bounds: Option<Bounds<Pixels>>,
    /// Flux patch: what the lines were shaped from, to shape them again at the width the layout
    /// finally gave the text (`TextLayout::prepaint`).
    source: Option<Rc<TextSource>>,
}

/// Flux patch: a text with its style, as `TextLayout::layout` shapes it.
struct TextSource {
    text: SharedString,
    runs: Vec<TextRun>,
    font: Font,
    font_size: Pixels,
    line_height: Pixels,
    /// `white_space: normal`: the text wraps at the width it gets.
    wraps: bool,
    line_clamp: Option<usize>,
    /// `text_overflow: truncate`: the text is cut to the width it gets, with this suffix.
    truncation_suffix: Option<SharedString>,
}

impl TextSource {
    /// The lines wrapped at `wrap_width` and cut to `truncate_width`, the length of the text they
    /// show and their size.
    fn shape(
        &self,
        wrap_width: Option<Pixels>,
        truncate_width: Option<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<(SmallVec<[WrappedLine; 1]>, usize, Size<Pixels>)> {
        let mut line_wrapper = cx
            .text_system()
            .line_wrapper(self.font.clone(), self.font_size);
        // Truncation shortens the runs to the text it keeps — a measurement at another width
        // starts from the text's own runs.
        let mut runs = self.runs.clone();
        let text = match (truncate_width, &self.truncation_suffix) {
            // Flux patch: a text of several lines is cut where the last of them ends.
            (Some(_), Some(suffix))
                if let (Some(wrap_width), Some(max_lines @ 2..)) =
                    (wrap_width, self.line_clamp) =>
            {
                self.clamp(
                    max_lines,
                    wrap_width,
                    suffix,
                    &mut line_wrapper,
                    &mut runs,
                    window,
                )
            }
            (Some(truncate_width), Some(suffix)) => {
                // Flux patch: `line_wrapper` sums unkerned per-character widths, which can exceed
                // CoreText/DirectWrite's kerned line width by 1–2 px. When a shrink-to-fit text
                // element is later measured at its own shaped width, that unkerned over-estimate
                // falsely truncated labels like "Работает…" to "Работае…". Check the real shaped
                // width first before accepting truncation.
                let truncated = line_wrapper.truncate_line(
                    self.text.clone(),
                    truncate_width,
                    suffix,
                    &mut runs,
                );
                // The suffix may have as many bytes as the letters it stands for.
                if truncated != self.text
                    && self.text.len() <= 512
                    && let Some(full_lines) = window
                        .text_system()
                        .shape_text(
                            self.text.clone(),
                            self.font_size,
                            &self.runs,
                            wrap_width,
                            self.line_clamp,
                        )
                        .log_err()
                {
                    let mut full_size: Size<Pixels> = Size::default();
                    for line in &full_lines {
                        let line_size = line.size(self.line_height);
                        full_size.height += line_size.height;
                        full_size.width = full_size.width.max(line_size.width).ceil();
                    }
                    if full_size.width <= truncate_width {
                        return Some((full_lines, self.text.len(), full_size));
                    }
                }
                truncated
            }
            _ => self.text.clone(),
        };
        let len = text.len();
        let lines = window
            .text_system()
            .shape_text(
                text,
                self.font_size,
                &runs,
                wrap_width,      // Wrap if we know the width.
                self.line_clamp, // Limit the number of lines if line_clamp is set.
            )
            .log_err()?;
        let mut size: Size<Pixels> = Size::default();
        for line in &lines {
            let line_size = line.size(self.line_height);
            size.height += line_size.height;
            size.width = size.width.max(line_size.width).ceil();
        }
        Some((lines, len, size))
    }

    /// Flux patch: the text of at most `max_lines` lines of `wrap_width`. One that goes on keeps the
    /// whole words of the last line and ends with `suffix`, as `line-clamp` of CSS; `runs` are cut
    /// with it.
    fn clamp(
        &self,
        max_lines: usize,
        wrap_width: Pixels,
        suffix: &str,
        line_wrapper: &mut LineWrapper,
        runs: &mut Vec<TextRun>,
        window: &mut Window,
    ) -> SharedString {
        // More than the lines may hold isn't shaped.
        let text = line_wrapper.truncate_line(
            self.text.clone(),
            wrap_width * (max_lines + 1),
            suffix,
            runs,
        );
        let Some(lines) = window
            .text_system()
            .shape_text(text.clone(), self.font_size, runs, Some(wrap_width), None)
            .log_err()
        else {
            return text;
        };
        let suffix_width = line_wrapper.width_of(suffix);
        // The rows left and where the line begins in the text.
        let mut rows_left = max_lines;
        let mut line_start = 0;
        for (ix, line) in lines.iter().enumerate() {
            let boundaries = line.wrap_boundaries();
            let rows = boundaries.len() + 1;
            if rows < rows_left || (rows == rows_left && ix + 1 == lines.len()) {
                rows_left -= rows;
                line_start += line.len() + 1;
                continue;
            }
            // The last row in sight is in this line, and the text goes on after it.
            let layout = &line.unwrapped_layout;
            let glyph =
                |boundary: &WrapBoundary| &layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix];
            let (row_start, row_x) = match rows_left {
                0 | 1 => (0, px(0.)),
                row => {
                    let first = glyph(&boundaries[row - 2]);
                    (first.index, first.position.x)
                }
            };
            let row_end = boundaries
                .get(rows_left.saturating_sub(1))
                .map_or(line.len(), |boundary| glyph(boundary).index);
            let row = &text[line_start + row_start..line_start + row_end];
            let mut kept = row_start + row.trim_end().len();
            let room = row_x + wrap_width - suffix_width;
            if layout.x_for_index(kept) > room {
                kept = layout.index_for_x(room).unwrap_or(kept).clamp(row_start, kept);
            }
            let shown = text[..line_start + kept].trim_end();
            let clamped = SharedString::from(format!("{shown}{suffix}"));
            update_runs_after_truncation(&clamped, suffix, runs);
            return clamped;
        }
        text
    }
}

impl TextLayout {
    fn layout(
        &self,
        text: SharedString,
        runs: Option<Vec<TextRun>>,
        window: &mut Window,
        _: &mut App,
    ) -> LayoutId {
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let line_height = text_style
            .line_height
            .to_pixels(font_size.into(), window.rem_size());

        let runs = if let Some(runs) = runs {
            runs
        } else {
            vec![text_style.to_run(text.len())]
        };

        let source = Rc::new(TextSource {
            text,
            runs,
            font: text_style.font(),
            font_size,
            line_height,
            wraps: text_style.white_space == WhiteSpace::Normal,
            line_clamp: text_style.line_clamp,
            truncation_suffix: text_style
                .text_overflow
                .clone()
                .map(|overflow| match overflow {
                    TextOverflow::Truncate(suffix) => suffix,
                }),
        });

        window.request_measured_layout(Default::default(), {
            let element_state = self.clone();

            move |known_dimensions, available_space, window, cx| {
                let wrap_width = if source.wraps {
                    known_dimensions.width.or(match available_space.width {
                        crate::AvailableSpace::Definite(x) => Some(x),
                        _ => None,
                    })
                } else {
                    None
                };

                let truncate_width = if source.truncation_suffix.is_some() {
                    known_dimensions.width.or(match available_space.width {
                        crate::AvailableSpace::Definite(x) => match source.line_clamp {
                            Some(max_lines) => Some(x * max_lines),
                            None => Some(x),
                        },
                        _ => None,
                    })
                } else {
                    None
                };

                if let Some(text_layout) = element_state.0.borrow().as_ref()
                    && text_layout.size.is_some()
                    && (wrap_width.is_none() || wrap_width == text_layout.wrap_width)
                    // Flux patch: truncated at the same width.
                    && text_layout.truncate_width == truncate_width
                {
                    return text_layout.size.unwrap();
                }

                let (lines, len, size) = source
                    .shape(wrap_width, truncate_width, window, cx)
                    .unwrap_or_default();
                element_state.0.borrow_mut().replace(TextLayoutInner {
                    lines,
                    len,
                    line_height,
                    wrap_width,
                    truncate_width,
                    size: Some(size),
                    bounds: None,
                    source: Some(source.clone()),
                });

                size
            }
        })
    }

    fn prepaint(&self, bounds: Bounds<Pixels>, text: &str, window: &mut Window, cx: &mut App) {
        let mut element_state = self.0.borrow_mut();
        let element_state = element_state
            .as_mut()
            .with_context(|| format!("measurement has not been performed on {text}"))
            .unwrap();
        element_state.bounds = Some(bounds);

        // Flux patch: the lines are those of the text's last measurement, and that is not always
        // at the width the layout finally gave it. Taffy measures a text several times in one
        // layout, a block container lays its children out while measuring itself, and a cached
        // result skips the later calls: Claude's question card drew its options a letter wide.
        // Shape the lines again when they don't fit the final width, or were wrapped or cut for a
        // narrower one.
        let Some(source) = element_state.source.clone() else {
            return;
        };
        if !source.wraps && source.truncation_suffix.is_none() {
            return;
        }
        let width = bounds.size.width;
        // Line widths are rounded up to whole pixels.
        let slack = px(1.);
        let overflows = element_state
            .size
            .is_some_and(|size| size.width > width + slack);
        let wrapped_narrower = element_state
            .wrap_width
            .is_some_and(|wrap_width| wrap_width + slack < width)
            && element_state
                .lines
                .iter()
                .any(|line| !line.wrap_boundaries().is_empty());
        let cut_narrower = element_state
            .truncate_width
            .is_some_and(|truncate_width| truncate_width + slack < width);
        if !(overflows || wrapped_narrower || cut_narrower) {
            return;
        }
        let wrap_width = source.wraps.then_some(width);
        let truncate_width = source
            .truncation_suffix
            .is_some()
            .then(|| match source.line_clamp {
                Some(max_lines) => width * max_lines,
                None => width,
            });
        if let Some((lines, len, size)) = source.shape(wrap_width, truncate_width, window, cx) {
            element_state.lines = lines;
            element_state.len = len;
            element_state.wrap_width = wrap_width;
            element_state.truncate_width = truncate_width;
            element_state.size = Some(size);
        }
    }

    fn paint(&self, text: &str, window: &mut Window, cx: &mut App) {
        let element_state = self.0.borrow();
        let element_state = element_state
            .as_ref()
            .with_context(|| format!("measurement has not been performed on {text}"))
            .unwrap();
        let bounds = element_state
            .bounds
            .with_context(|| format!("prepaint has not been performed on {text}"))
            .unwrap();

        let line_height = element_state.line_height;
        let mut line_origin = bounds.origin;
        let text_style = window.text_style();
        for line in &element_state.lines {
            line.paint_background(
                line_origin,
                line_height,
                text_style.text_align,
                Some(bounds),
                window,
                cx,
            )
            .log_err();
            line.paint(
                line_origin,
                line_height,
                text_style.text_align,
                Some(bounds),
                window,
                cx,
            )
            .log_err();
            line_origin.y += line.size(line_height).height;
        }
    }

    /// Get the byte index into the input of the pixel position.
    pub fn index_for_position(&self, mut position: Point<Pixels>) -> Result<usize, usize> {
        let element_state = self.0.borrow();
        let element_state = element_state
            .as_ref()
            .expect("measurement has not been performed");
        let bounds = element_state
            .bounds
            .expect("prepaint has not been performed");

        if position.y < bounds.top() {
            return Err(0);
        }

        let line_height = element_state.line_height;
        let mut line_origin = bounds.origin;
        let mut line_start_ix = 0;
        for line in &element_state.lines {
            let line_bottom = line_origin.y + line.size(line_height).height;
            if position.y > line_bottom {
                line_origin.y = line_bottom;
                line_start_ix += line.len() + 1;
            } else {
                let position_within_line = position - line_origin;
                match line.index_for_position(position_within_line, line_height) {
                    Ok(index_within_line) => return Ok(line_start_ix + index_within_line),
                    Err(index_within_line) => return Err(line_start_ix + index_within_line),
                }
            }
        }

        Err(line_start_ix.saturating_sub(1))
    }

    /// Get the pixel position for the given byte index.
    pub fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
        let element_state = self.0.borrow();
        let element_state = element_state
            .as_ref()
            .expect("measurement has not been performed");
        let bounds = element_state
            .bounds
            .expect("prepaint has not been performed");
        let line_height = element_state.line_height;

        let mut line_origin = bounds.origin;
        let mut line_start_ix = 0;

        for line in &element_state.lines {
            let line_end_ix = line_start_ix + line.len();
            if index < line_start_ix {
                break;
            } else if index > line_end_ix {
                line_origin.y += line.size(line_height).height;
                line_start_ix = line_end_ix + 1;
                continue;
            } else {
                let ix_within_line = index - line_start_ix;
                return Some(line_origin + line.position_for_index(ix_within_line, line_height)?);
            }
        }

        None
    }

    /// Retrieve the layout for the line containing the given byte index.
    pub fn line_layout_for_index(&self, index: usize) -> Option<Arc<WrappedLineLayout>> {
        let element_state = self.0.borrow();
        let element_state = element_state
            .as_ref()
            .expect("measurement has not been performed");
        let bounds = element_state
            .bounds
            .expect("prepaint has not been performed");
        let line_height = element_state.line_height;

        let mut line_origin = bounds.origin;
        let mut line_start_ix = 0;

        for line in &element_state.lines {
            let line_end_ix = line_start_ix + line.len();
            if index < line_start_ix {
                break;
            } else if index > line_end_ix {
                line_origin.y += line.size(line_height).height;
                line_start_ix = line_end_ix + 1;
                continue;
            } else {
                return Some(line.layout.clone());
            }
        }

        None
    }

    /// The bounds of this layout.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.0.borrow().as_ref().unwrap().bounds.unwrap()
    }

    /// The line height for this layout.
    pub fn line_height(&self) -> Pixels {
        self.0.borrow().as_ref().unwrap().line_height
    }

    /// The UTF-8 length of the underlying text.
    pub fn len(&self) -> usize {
        self.0.borrow().as_ref().unwrap().len
    }

    /// The text for this layout.
    pub fn text(&self) -> String {
        self.0
            .borrow()
            .as_ref()
            .unwrap()
            .lines
            .iter()
            .map(|s| s.text.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The text for this layout (with soft-wraps as newlines)
    pub fn wrapped_text(&self) -> String {
        let mut lines = Vec::new();
        for wrapped in self.0.borrow().as_ref().unwrap().lines.iter() {
            let mut seen = 0;
            for boundary in wrapped.layout.wrap_boundaries.iter() {
                let index = wrapped.layout.unwrapped_layout.runs[boundary.run_ix].glyphs
                    [boundary.glyph_ix]
                    .index;

                lines.push(wrapped.text[seen..index].to_string());
                seen = index;
            }
            lines.push(wrapped.text[seen..].to_string());
        }

        lines.join("\n")
    }
}

/// A text element that can be interacted with.
pub struct InteractiveText {
    element_id: ElementId,
    text: StyledText,
    click_listener:
        Option<Box<dyn Fn(&[Range<usize>], InteractiveTextClickEvent, &mut Window, &mut App)>>,
    hover_listener: Option<Box<dyn Fn(Option<usize>, MouseMoveEvent, &mut Window, &mut App)>>,
    tooltip_builder: Option<Rc<dyn Fn(usize, &mut Window, &mut App) -> Option<AnyView>>>,
    tooltip_id: Option<TooltipId>,
    clickable_ranges: Vec<Range<usize>>,
}

struct InteractiveTextClickEvent {
    mouse_down_index: usize,
    mouse_up_index: usize,
}

#[doc(hidden)]
#[derive(Default)]
pub struct InteractiveTextState {
    mouse_down_index: Rc<Cell<Option<usize>>>,
    hovered_index: Rc<Cell<Option<usize>>>,
    active_tooltip: Rc<RefCell<Option<ActiveTooltip>>>,
}

/// InteractiveTest is a wrapper around StyledText that adds mouse interactions.
impl InteractiveText {
    /// Creates a new InteractiveText from the given text.
    pub fn new(id: impl Into<ElementId>, text: StyledText) -> Self {
        Self {
            element_id: id.into(),
            text,
            click_listener: None,
            hover_listener: None,
            tooltip_builder: None,
            tooltip_id: None,
            clickable_ranges: Vec::new(),
        }
    }

    /// on_click is called when the user clicks on one of the given ranges, passing the index of
    /// the clicked range.
    pub fn on_click(
        mut self,
        ranges: Vec<Range<usize>>,
        listener: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.click_listener = Some(Box::new(move |ranges, event, window, cx| {
            for (range_ix, range) in ranges.iter().enumerate() {
                if range.contains(&event.mouse_down_index) && range.contains(&event.mouse_up_index)
                {
                    listener(range_ix, window, cx);
                }
            }
        }));
        self.clickable_ranges = ranges;
        self
    }

    /// on_hover is called when the mouse moves over a character within the text, passing the
    /// index of the hovered character, or None if the mouse leaves the text.
    pub fn on_hover(
        mut self,
        listener: impl Fn(Option<usize>, MouseMoveEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.hover_listener = Some(Box::new(listener));
        self
    }

    /// tooltip lets you specify a tooltip for a given character index in the string.
    pub fn tooltip(
        mut self,
        builder: impl Fn(usize, &mut Window, &mut App) -> Option<AnyView> + 'static,
    ) -> Self {
        self.tooltip_builder = Some(Rc::new(builder));
        self
    }
}

impl Element for InteractiveText {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.element_id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.text.request_layout(None, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        window.with_optional_element_state::<InteractiveTextState, _>(
            global_id,
            |interactive_state, window| {
                let mut interactive_state = interactive_state
                    .map(|interactive_state| interactive_state.unwrap_or_default());

                if let Some(interactive_state) = interactive_state.as_mut() {
                    if self.tooltip_builder.is_some() {
                        self.tooltip_id =
                            set_tooltip_on_window(&interactive_state.active_tooltip, window);
                    } else {
                        // If there is no longer a tooltip builder, remove the active tooltip.
                        interactive_state.active_tooltip.take();
                    }
                }

                self.text
                    .prepaint(None, inspector_id, bounds, state, window, cx);
                let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                (hitbox, interactive_state)
            },
        )
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let current_view = window.current_view();
        let text_layout = self.text.layout().clone();
        window.with_element_state::<InteractiveTextState, _>(
            global_id.unwrap(),
            |interactive_state, window| {
                let mut interactive_state = interactive_state.unwrap_or_default();
                if let Some(click_listener) = self.click_listener.take() {
                    let mouse_position = window.mouse_position();
                    if let Ok(ix) = text_layout.index_for_position(mouse_position)
                        && self
                            .clickable_ranges
                            .iter()
                            .any(|range| range.contains(&ix))
                    {
                        window.set_cursor_style(crate::CursorStyle::PointingHand, hitbox)
                    }

                    let text_layout = text_layout.clone();
                    // Flux patch: both listeners at once. A tap's press and release can come within
                    // one frame, and a release that waits for the next frame to be listened to is lost.
                    let mouse_down = interactive_state.mouse_down_index.clone();
                    window.on_mouse_event({
                        let hitbox = hitbox.clone();
                        let text_layout = text_layout.clone();
                        let mouse_down = mouse_down.clone();
                        move |event: &MouseDownEvent, phase, window, _| {
                            if phase == DispatchPhase::Bubble
                                && hitbox.is_hovered(window)
                                && let Ok(mouse_down_index) =
                                    text_layout.index_for_position(event.position)
                            {
                                mouse_down.set(Some(mouse_down_index));
                                window.refresh();
                            }
                        }
                    });
                    let hitbox = hitbox.clone();
                    let clickable_ranges = mem::take(&mut self.clickable_ranges);
                    window.on_mouse_event(
                        move |event: &MouseUpEvent, phase, window: &mut Window, cx| {
                            if phase != DispatchPhase::Bubble {
                                return;
                            }
                            let Some(mouse_down_index) = mouse_down.take() else {
                                return;
                            };
                            if hitbox.is_hovered(window)
                                && let Ok(mouse_up_index) =
                                    text_layout.index_for_position(event.position)
                            {
                                click_listener(
                                    &clickable_ranges,
                                    InteractiveTextClickEvent {
                                        mouse_down_index,
                                        mouse_up_index,
                                    },
                                    window,
                                    cx,
                                )
                            }
                            window.refresh();
                        },
                    );
                }

                window.on_mouse_event({
                    let mut hover_listener = self.hover_listener.take();
                    let hitbox = hitbox.clone();
                    let text_layout = text_layout.clone();
                    let hovered_index = interactive_state.hovered_index.clone();
                    move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
                            let current = hovered_index.get();
                            let updated = text_layout.index_for_position(event.position).ok();
                            if current != updated {
                                hovered_index.set(updated);
                                if let Some(hover_listener) = hover_listener.as_ref() {
                                    hover_listener(updated, event.clone(), window, cx);
                                }
                                cx.notify(current_view);
                            }
                        }
                    }
                });

                if let Some(tooltip_builder) = self.tooltip_builder.clone() {
                    let active_tooltip = interactive_state.active_tooltip.clone();
                    let build_tooltip = Rc::new({
                        let tooltip_is_hoverable = false;
                        let text_layout = text_layout.clone();
                        move |window: &mut Window, cx: &mut App| {
                            text_layout
                                .index_for_position(window.mouse_position())
                                .ok()
                                .and_then(|position| tooltip_builder(position, window, cx))
                                .map(|view| (view, tooltip_is_hoverable))
                        }
                    });

                    // Use bounds instead of testing hitbox since this is called during prepaint.
                    let check_is_hovered_during_prepaint = Rc::new({
                        let source_bounds = hitbox.bounds;
                        let text_layout = text_layout.clone();
                        let pending_mouse_down = interactive_state.mouse_down_index.clone();
                        move |window: &Window| {
                            text_layout
                                .index_for_position(window.mouse_position())
                                .is_ok()
                                && source_bounds.contains(&window.mouse_position())
                                && pending_mouse_down.get().is_none()
                        }
                    });

                    let check_is_hovered = Rc::new({
                        let hitbox = hitbox.clone();
                        let text_layout = text_layout.clone();
                        let pending_mouse_down = interactive_state.mouse_down_index.clone();
                        move |window: &Window| {
                            text_layout
                                .index_for_position(window.mouse_position())
                                .is_ok()
                                && hitbox.is_hovered(window)
                                && pending_mouse_down.get().is_none()
                        }
                    });

                    register_tooltip_mouse_handlers(
                        &active_tooltip,
                        self.tooltip_id,
                        build_tooltip,
                        check_is_hovered,
                        check_is_hovered_during_prepaint,
                        window,
                    );
                }

                self.text
                    .paint(None, inspector_id, bounds, &mut (), &mut (), window, cx);

                ((), interactive_state)
            },
        );
    }
}

impl IntoElement for InteractiveText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        self as gpui, AvailableSpace, DrawPhase, TestAppContext, TextStyleRefinement, point, size,
    };

    /// Lays `text` out alone at `width` (a measurement, as taffy's measuring passes make), in the
    /// window's text style refined by `style`.
    fn measured(
        text: &SharedString,
        width: Pixels,
        style: Option<TextStyleRefinement>,
        window: &mut Window,
        cx: &mut App,
    ) -> TextLayout {
        let layout = TextLayout::default();
        window.with_text_style(style, |window| {
            let id = layout.layout(text.clone(), None, window, cx);
            window.compute_layout(
                id,
                size(AvailableSpace::Definite(width), AvailableSpace::MinContent),
                cx,
            );
        });
        layout
    }

    fn bounds(width: Pixels) -> Bounds<Pixels> {
        Bounds::new(point(px(0.), px(0.)), size(width, px(100.)))
    }

    fn wrapped(layout: &TextLayout) -> bool {
        let inner = layout.0.borrow();
        let inner = inner.as_ref().unwrap();
        inner
            .lines
            .iter()
            .any(|line| !line.wrap_boundaries().is_empty())
    }

    #[gpui::test]
    fn a_text_measured_narrow_is_drawn_at_its_final_width(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let text = SharedString::from("alpha beta gamma delta");
            let layout = measured(&text, px(40.), None, window, cx);
            assert!(wrapped(&layout), "40 px wraps the text");

            layout.prepaint(bounds(px(2000.)), &text, window, cx);
            assert!(!wrapped(&layout), "the final width holds it on one line");
            let inner = layout.0.borrow();
            let inner = inner.as_ref().unwrap();
            assert_eq!(inner.wrap_width, Some(px(2000.)));
            assert_eq!(inner.lines.len(), 1);
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn lines_shaped_for_the_final_width_stay(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let text = SharedString::from("alpha beta gamma delta");
            let layout = measured(&text, px(40.), None, window, cx);
            let (before, lines_width) = {
                let inner = layout.0.borrow();
                let inner = inner.as_ref().unwrap();
                (inner.lines[0].layout.clone(), inner.size.unwrap().width)
            };

            // The box the text got: as wide as it was measured, or narrower around its lines.
            for width in [px(40.), lines_width] {
                layout.prepaint(bounds(width), &text, window, cx);
                let inner = layout.0.borrow();
                let inner = inner.as_ref().unwrap();
                assert_eq!(inner.wrap_width, Some(px(40.)));
                assert!(Arc::ptr_eq(&inner.lines[0].layout, &before));
            }
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn a_text_of_several_lines_ends_with_the_suffix_on_the_last_one(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let clamped = |text: &str, width: f32, window: &mut Window, cx: &mut App| {
                let style = TextStyleRefinement {
                    line_clamp: Some(2),
                    text_overflow: Some(TextOverflow::Truncate("…".into())),
                    ..Default::default()
                };
                let layout = measured(&text.to_string().into(), px(width), Some(style), window, cx);
                let inner = layout.0.borrow();
                let inner = inner.as_ref().unwrap();
                let rows: usize = inner
                    .lines
                    .iter()
                    .map(|line| line.wrap_boundaries().len() + 1)
                    .sum();
                let shown: Vec<String> = inner.lines.iter().map(|line| line.text.to_string()).collect();
                (rows, shown.join("\n"))
            };
            let words = "Проверить контраст второстепенного текста на светлых и тёмных схемах";
            let whole = clamped(words, 2000., window, cx);
            assert_eq!(whole, (1, words.to_string()), "it fits: nothing is cut");

            for width in [60., 90., 150., 200., 240.] {
                let (rows, shown) = clamped(words, width, window, cx);
                assert!(rows <= 2, "{width}: {rows} rows");
                assert!(shown.ends_with('…'), "{width}: {shown}");
                let kept = shown.trim_end_matches('…');
                assert!(words.starts_with(kept) && kept.len() < words.len(), "{width}: {shown}");
            }
            // The rest is behind a line break.
            let (rows, shown) = clamped("one\ntwo\nthree", 2000., window, cx);
            assert_eq!((rows, shown.as_str()), (2, "one\ntwo…"));
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn a_text_cut_narrow_is_cut_again_at_its_final_width(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let text = SharedString::from("alpha beta gamma delta");
            let style = TextStyleRefinement {
                white_space: Some(WhiteSpace::Nowrap),
                text_overflow: Some(TextOverflow::Truncate("…".into())),
                ..Default::default()
            };
            let layout = measured(&text, px(40.), Some(style), window, cx);
            assert!(layout.0.borrow().as_ref().unwrap().len < text.len());

            layout.prepaint(bounds(px(2000.)), &text, window, cx);
            let inner = layout.0.borrow();
            let inner = inner.as_ref().unwrap();
            assert_eq!(inner.len, text.len(), "nothing cut at the final width");
            assert_eq!(inner.truncate_width, Some(px(2000.)));
            window.invalidator.set_phase(DrawPhase::None);
        });
    }

    #[gpui::test]
    fn a_truncated_text_keeps_itself_at_its_own_measured_width(cx: &mut TestAppContext) {
        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            window.invalidator.set_phase(DrawPhase::Prepaint);
            let style = TextStyleRefinement {
                white_space: Some(WhiteSpace::Nowrap),
                text_overflow: Some(TextOverflow::Truncate("…".into())),
                ..Default::default()
            };
            for sample in [
                "Работает…",
                "Думает…",
                "Пишет…",
                "Выполняет Bash…",
                "Сжимает переписку…",
                "Запуск Gemini…",
                "Working…",
            ] {
                let text = SharedString::from(sample);
                let intrinsic = measured(&text, px(2000.), Some(style.clone()), window, cx);
                let own_width = intrinsic.0.borrow().as_ref().unwrap().size.unwrap().width;
                let exact = measured(&text, own_width, Some(style.clone()), window, cx);
                let inner = exact.0.borrow();
                let inner = inner.as_ref().unwrap();
                assert_eq!(
                    inner.len,
                    text.len(),
                    "'{sample}' was falsely truncated at its own width {own_width:?}"
                );
            }
            window.invalidator.set_phase(DrawPhase::None);
        });
    }
}
