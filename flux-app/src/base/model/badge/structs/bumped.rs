use gpui::ElementId;

/// The element of [`bump`](crate::base::model::badge::implementations::count_bump::bump).
pub struct Bumped<E> {
    pub(in crate::base::model::badge) id: ElementId,
    pub(in crate::base::model::badge) count: usize,
    pub(in crate::base::model::badge) element: Option<E>,
}
