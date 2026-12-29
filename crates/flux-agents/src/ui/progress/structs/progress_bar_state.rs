use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, Window};

use crate::model::progress::{BoardHint, ProgressState};
use flux_base::motion::Disclosure;

pub type BoardCallback = Rc<dyn Fn(&mut Window, &mut App)>;
pub type AnswerCallback = Rc<dyn Fn(String, usize, &mut Window, &mut App)>;
pub type ActionCallback = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub type StepCallback = Rc<dyn Fn(String, &mut Window, &mut App)>;

/// UI state and integration hooks for the progress strip owned by [`crate::chat::AgentChat`].
pub struct ProgressBarState {
    pub(crate) model: ProgressState,
    pub(crate) board: BoardHint,
    pub(crate) disclosure: Disclosure<()>,
    /// Last measured width of the strip in logical pixels; updated without frames at rest.
    pub(in crate::ui::progress) width: Rc<Cell<f32>>,
    pub(in crate::ui::progress) on_show_board: Option<BoardCallback>,
    pub(in crate::ui::progress) on_return_to_chat: Option<BoardCallback>,
    pub(in crate::ui::progress) on_answer_custom: Option<AnswerCallback>,
    pub(in crate::ui::progress) on_custom_action: Option<ActionCallback>,
    pub(in crate::ui::progress) on_step_click: Option<StepCallback>,
}
