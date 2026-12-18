//! The places a server answers with, as targets without duplicates.

use std::collections::HashSet;

use flux_lsp::lsp_types::{self, GotoDefinitionResponse, Location};
use flux_lsp::position;

use crate::editor::api::NavTarget;

/// Places of a definition response; `LocationLink`s point at the name (`targetSelectionRange`).
/// Places outside files (other URI schemes) are dropped, duplicates removed.
pub(crate) fn from_definition(response: Option<GotoDefinitionResponse>) -> Vec<NavTarget> {
    let places: Vec<(lsp_types::Uri, lsp_types::Range)> = match response {
        None => Vec::new(),
        Some(GotoDefinitionResponse::Scalar(location)) => vec![(location.uri, location.range)],
        Some(GotoDefinitionResponse::Array(locations)) => locations
            .into_iter()
            .map(|location| (location.uri, location.range))
            .collect(),
        Some(GotoDefinitionResponse::Link(links)) => links
            .into_iter()
            .map(|link| (link.target_uri, link.target_selection_range))
            .collect(),
    };
    targets(places)
}

/// Places of a references response.
pub(crate) fn from_locations(locations: Vec<Location>) -> Vec<NavTarget> {
    targets(
        locations
            .into_iter()
            .map(|location| (location.uri, location.range)),
    )
}

pub(in crate::editor::model::locations) fn targets(
    places: impl IntoIterator<Item = (lsp_types::Uri, lsp_types::Range)>,
) -> Vec<NavTarget> {
    let mut seen = HashSet::new();
    places
        .into_iter()
        .filter_map(|(uri, range)| {
            let path = position::path_from_uri(&uri)?;
            Some(NavTarget { path, range })
        })
        .filter(|target| seen.insert((target.path.clone(), target.range)))
        .collect()
}
