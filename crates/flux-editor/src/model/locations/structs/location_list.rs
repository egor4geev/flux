use std::rc::Rc;

use flux_search::FuzzyMatch;
use gpui::{App, Window};

use crate::locations::NavTarget;
use crate::model::locations::{ListKind, LocationRow};
use crate::navigation::Place;

/// Invoked when the user confirms a row in [`LocationList`].
pub type LocationConfirmFn = Rc<dyn Fn(NavTarget, Option<Place>, &mut Window, &mut App)>;

pub struct LocationList {
    pub(in crate::model::locations) kind: ListKind,
    pub(in crate::model::locations) rows: Vec<LocationRow>,
    /// What the query is matched against: the code, then the place ("text src/a.rs:12").
    pub(in crate::model::locations) labels: Vec<String>,
    pub(in crate::model::locations) matches: Vec<FuzzyMatch>,
    /// The query is not empty: matched characters are highlighted instead of the symbol.
    pub(in crate::model::locations) filtering: bool,
    pub(in crate::model::locations) files: usize,
    pub(in crate::model::locations) on_confirm: LocationConfirmFn,
    /// Where the cursor was: Back returns there.
    pub(in crate::model::locations) origin: Option<Place>,
}
