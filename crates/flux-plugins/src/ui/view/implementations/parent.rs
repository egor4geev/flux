use crate::ui::view::Parent;

impl Parent {
    /// Its elements stand side by side.
    pub(in crate::ui::view) fn is_row(self) -> bool {
        matches!(
            self,
            Parent::Row | Parent::Strip | Parent::Line | Parent::Foot
        )
    }

    /// The part around it has the insets: its elements have none.
    fn in_part(self) -> bool {
        matches!(
            self,
            Parent::Block | Parent::Line | Parent::Foot | Parent::Middle
        )
    }

    /// What a plain column in it is to its own elements.
    pub(in crate::ui::view) fn column(self) -> Parent {
        match self.in_part() {
            true => Parent::Block,
            false => Parent::Column,
        }
    }

    /// The same of a plain row.
    pub(in crate::ui::view) fn row(self) -> Parent {
        match self.in_part() {
            true => Parent::Line,
            false => Parent::Row,
        }
    }

    /// An element in it keeps to the island's inset by itself.
    pub(in crate::ui::view) fn insets(self) -> bool {
        matches!(self, Parent::Root | Parent::Column)
    }
}
