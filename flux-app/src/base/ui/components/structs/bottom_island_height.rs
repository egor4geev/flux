/// The height of the island under the editor. The terminal panel and the Git window take turns in
/// it and share it: switching between them (⌥F12, ⌘9) doesn't move the editor.
#[derive(Clone)]
pub struct BottomIslandHeight(
    pub(in crate::base::ui::components) std::rc::Rc<std::cell::Cell<f32>>,
);
