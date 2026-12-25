use std::rc::Rc;

use gpui::{Bounds, Pixels, Point};

use crate::element::LayoutCache;
use crate::model::view::{Autoscroll, Glide};
use crate::scrollbar::ScrollbarState;
use crate::wrap::WrapMap;

/// What each view of an editor keeps for itself. An editor is in sight twice when a file and its
/// diff are in areas side by side: each scrolls on its own, and the diff folds what didn't change.
/// The fields are [`Editor`]'s own, put aside while another view is in front ([`Editor::enter`]).
///
/// [`Editor`]: crate::Editor
/// [`Editor::enter`]: crate::Editor::enter
#[derive(Default)]
pub struct Sight {
    pub(in crate::ui::view) scroll: Point<f32>,
    pub(in crate::ui::view) autoscroll: Option<Autoscroll>,
    pub(in crate::ui::view) glide: Option<Glide>,
    pub(in crate::ui::view) glide_x: Option<Glide>,
    pub(in crate::ui::view) glide_next: bool,
    pub(in crate::ui::view) layout: Option<Rc<LayoutCache>>,
    pub(in crate::ui::view) wrap: WrapMap,
    pub(in crate::ui::view) scrollbar: ScrollbarState,
    pub(in crate::ui::view) blame_column: Option<Bounds<Pixels>>,
    pub(in crate::ui::view) decorations: Option<Rc<crate::diff_view::Decorations>>,
    pub(in crate::ui::view) reach: f32,
    pub(in crate::ui::view) host_wraps: bool,
}
