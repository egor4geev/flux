use crate::base::links::Link;
use crate::editor::model::markdown_preview::Destination;

/// What a clickable range of the preview's text does.
pub(in crate::editor::ui::markdown_preview) enum Target {
    Go(Destination),
    Plugin(Link),
}
