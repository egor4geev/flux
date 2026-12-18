use flux_search::FuzzyMatch;
use gpui::WeakEntity;

use crate::editor::model::locations::{ListKind, LocationRow};
use crate::editor::navigation::Place;
use crate::workspace::Workspace;

pub(crate) struct LocationList {
    pub(in crate::editor::model::locations) kind: ListKind,
    pub(in crate::editor::model::locations) rows: Vec<LocationRow>,
    /// What the query is matched against: the code, then the place ("text src/a.rs:12").
    pub(in crate::editor::model::locations) labels: Vec<String>,
    pub(in crate::editor::model::locations) matches: Vec<FuzzyMatch>,
    /// The query is not empty: matched characters are highlighted instead of the symbol.
    pub(in crate::editor::model::locations) filtering: bool,
    pub(in crate::editor::model::locations) files: usize,
    pub(in crate::editor::model::locations) workspace: WeakEntity<Workspace>,
    /// Where the cursor was: Back returns there.
    pub(in crate::editor::model::locations) origin: Option<Place>,
}
