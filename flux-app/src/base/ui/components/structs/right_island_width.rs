/// The width of the island on the right, shared by its tool windows (Notifications; plugins' windows
/// later): switching between them doesn't move the editor.
#[derive(Clone)]
pub struct RightIslandWidth(pub(in crate::base::ui::components) std::rc::Rc<std::cell::Cell<f32>>);
