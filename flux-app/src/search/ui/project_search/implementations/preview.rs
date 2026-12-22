use crate::search::ui::project_search::Preview;

impl Preview {
    pub(in crate::search::ui::project_search) fn is_empty(&self) -> bool {
        self.shown.is_none() && self.loading.is_none() && self.message.is_none()
    }
}
