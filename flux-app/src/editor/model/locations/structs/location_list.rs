use std::rc::Rc;

use flux_search::FuzzyMatch;
use gpui::{App, Window};

use crate::editor::locations::NavTarget;
use crate::editor::model::locations::{ListKind, LocationRow};
use crate::editor::navigation::Place;

/// Invoked when the user confirms a row in [`LocationList`].
pub type LocationConfirmFn = Rc<dyn Fn(NavTarget, Option<Place>, &mut Window, &mut App)>;

pub struct LocationList {
    pub(in crate::editor::model::locations) kind: ListKind,
    pub(in crate::editor::model::locations) rows: Vec<LocationRow>,
    /// What the query is matched against: the code, then the place ("text src/a.rs:12").
    pub(in crate::editor::model::locations) labels: Vec<String>,
    pub(in crate::editor::model::locations) matches: Vec<FuzzyMatch>,
    /// The query is not empty: matched characters are highlighted instead of the symbol.
    pub(in crate::editor::model::locations) filtering: bool,
    pub(in crate::editor::model::locations) files: usize,
    pub(in crate::editor::model::locations) on_confirm: LocationConfirmFn,
    /// Where the cursor was: Back returns there.
    pub(in crate::editor::model::locations) origin: Option<Place>,
}
