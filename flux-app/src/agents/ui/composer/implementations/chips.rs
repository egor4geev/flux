use crate::agents::ui::composer::Chips;

impl Chips {
    pub(in crate::agents::ui::composer) fn is_empty(&self) -> bool {
        self.context.is_none()
            && self.attachments.is_empty()
            && self.images.is_empty()
            && self.notice.is_none()
    }
}
