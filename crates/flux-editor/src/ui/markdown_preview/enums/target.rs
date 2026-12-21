use crate::model::markdown_preview::Destination;
use flux_base::links::Link;

/// What a clickable range of the preview's text does.
pub(in crate::ui::markdown_preview) enum Target {
    Go(Destination),
    Plugin(Link),
}
