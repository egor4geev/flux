use gpui::AnyElement;

pub struct Inert {
    pub(in crate::ui::motion) element: Option<AnyElement>,
}
