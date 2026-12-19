use gpui::{PaintQuad, Pixels, Point, ShapedLine};

use crate::editor::diagnostics;
use crate::editor::ui::blame;
use crate::editor::ui::element::LayoutCache;

pub struct PrepaintState {
    pub(in crate::editor::ui::element) layout: Option<LayoutCache>,
    pub(in crate::editor::ui::element) gutter: Vec<(ShapedLine, Point<Pixels>)>,
    pub(in crate::editor::ui::element) current_line: Option<PaintQuad>,
    /// Search matches, selections, and the IME underline are drawn under the text, within the text
    /// area.
    pub(in crate::editor::ui::element) highlights: Vec<PaintQuad>,
    pub(in crate::editor::ui::element) cursors: Vec<PaintQuad>,
    /// Language server diagnostics: underlines and line number colors.
    pub(in crate::editor::ui::element) diagnostics: diagnostics::DiagnosticsPaint,
    /// Git change markers in the gutter.
    pub(in crate::editor::ui::element) git: crate::editor::git_gutter::GutterPaint,
    /// Annotations (blame): a column left of the line numbers.
    pub(in crate::editor::ui::element) blame: blame::BlamePaint,
    /// A host view's decorations (the diff viewer): line backgrounds under everything, changed
    /// words under the text.
    pub(in crate::editor::ui::element) decorations: crate::editor::diff_view::DecorationsPaint,
    /// The placeholder of an empty commit message field.
    pub(in crate::editor::ui::element) placeholder: Option<(ShapedLine, Point<Pixels>)>,
    /// Soft-wrap signs (part 10.5): at the end of a wrapped row and before the part that goes on.
    pub(in crate::editor::ui::element) wrap_signs: Vec<(ShapedLine, Point<Pixels>)>,
}
