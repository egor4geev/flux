use gpui::{AnyElement, PaintQuad, Pixels, Point, ShapedLine};

use crate::diagnostics;
use crate::ui::blame;
use crate::ui::breakpoints::DebugPaint;
use crate::ui::element::LayoutCache;

pub struct PrepaintState {
    pub(in crate::ui::element) layout: Option<LayoutCache>,
    pub(in crate::ui::element) gutter: Vec<(ShapedLine, Point<Pixels>)>,
    pub(in crate::ui::element) current_line: Option<PaintQuad>,
    /// Search matches, selections, and the IME underline are drawn under the text, within the text
    /// area.
    pub(in crate::ui::element) highlights: Vec<PaintQuad>,
    pub(in crate::ui::element) cursors: Vec<PaintQuad>,
    /// Language server diagnostics: underlines and line number colors.
    pub(in crate::ui::element) diagnostics: diagnostics::DiagnosticsPaint,
    /// Git change markers in the gutter.
    pub(in crate::ui::element) git: crate::git_gutter::GutterPaint,
    /// The marks of what can be run, right of the line numbers.
    pub(in crate::ui::element) marks: Vec<AnyElement>,
    /// Breakpoints, left of the line numbers, and where the program being debugged stands.
    pub(in crate::ui::element) debug: DebugPaint,
    /// Annotations (blame): a column left of the line numbers.
    pub(in crate::ui::element) blame: blame::BlamePaint,
    /// A host view's decorations (the diff viewer): line backgrounds under everything, changed
    /// words under the text.
    pub(in crate::ui::element) decorations: crate::diff_view::DecorationsPaint,
    /// The placeholder of an empty commit message field.
    pub(in crate::ui::element) placeholder: Option<(ShapedLine, Point<Pixels>)>,
    /// Soft-wrap signs (part 10.5): at the end of a wrapped row and before the part that goes on.
    pub(in crate::ui::element) wrap_signs: Vec<(ShapedLine, Point<Pixels>)>,
}
