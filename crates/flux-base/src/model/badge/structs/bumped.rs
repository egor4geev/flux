use gpui::ElementId;

/// The element of [`bump`](crate::model::badge::implementations::count_bump::bump).
pub struct Bumped<E> {
    pub(in crate::model::badge) id: ElementId,
    pub(in crate::model::badge) count: usize,
    pub(in crate::model::badge) element: Option<E>,
}
