/// The width shared by the tools in the left island, so switching between them leaves the editor
/// in place.
#[derive(Clone)]
pub struct LeftIslandWidth(pub(in crate::ui::components) std::rc::Rc<std::cell::Cell<f32>>);
