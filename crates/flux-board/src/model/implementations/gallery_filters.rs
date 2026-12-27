use crate::api::gallery::ListColumn;
use crate::model::enums::gallery_project_filter::GalleryProjectFilter;
use crate::model::structs::gallery_filters::GalleryFilters;

impl GalleryFilters {
    /// True when any filter chip or search query is active.
    pub fn has_active_filters(&self) -> bool {
        self.project != GalleryProjectFilter::All
            || self.category.is_some()
            || self.when.is_some()
            || self.agent_id.is_some()
            || !self.query.trim().is_empty()
    }

    /// Resets all filter chips and the search query (preserves sort order).
    pub fn clear(&mut self) {
        self.project = GalleryProjectFilter::All;
        self.category = None;
        self.when = None;
        self.agent_id = None;
        self.query.clear();
    }

    /// Click on a table header column: toggles direction if already active, else selects it
    /// (ascending for Title, descending for dates and other columns, matching the prototype).
    pub fn toggle_list_column(&mut self, column: ListColumn) {
        if self.list_column == column {
            self.list_ascending = !self.list_ascending;
        } else {
            self.list_column = column;
            self.list_ascending = column == ListColumn::Title;
        }
    }
}
