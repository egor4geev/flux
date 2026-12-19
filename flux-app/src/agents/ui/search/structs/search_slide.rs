use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use crate::agents::ui::search::ChatSearch;

/// The bar sliding down from the top of the chat as it opens and back up as it closes, as the
/// file's find bar does (`find_bar`): how much of it shows, from and to, since when; the bar's
/// height as last laid out; a search that closed, drawn without input until its bar has slid away
/// (its marks and the focus have gone at once).
pub struct SearchSlide {
    pub(in crate::agents::ui::search) reveal: (f32, f32, Instant),
    pub(in crate::agents::ui::search) height: Rc<Cell<f32>>,
    pub(in crate::agents::ui::search) closed: Option<ChatSearch>,
}
