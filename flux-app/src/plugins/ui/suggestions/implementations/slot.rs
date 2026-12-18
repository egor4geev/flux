use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{EntityId, WeakEntity, Window};

use crate::base::motion;
use crate::plugins::ui::suggestions::{Content, Frame, Slot};
use crate::workspace::Workspace;

impl Slot {
    pub(in crate::plugins::ui::suggestions) fn new(workspace: WeakEntity<Workspace>) -> Self {
        Self {
            workspace,
            editor: None,
            content: None,
            leaving: None,
            reveal: (0., 0., Instant::now()),
            height: Rc::new(Cell::new(0.)),
        }
    }

    /// How far the slide has come (0 → 1) and how much of the room shows.
    fn revealed(&self) -> (f32, f32) {
        let (from, to, since) = self.reveal;
        if from == to {
            // At rest (another editor's banner is simply there).
            return (1., to);
        }
        let (t, _) = motion::SMOOTH.at(since.elapsed());
        (t, motion::lerp(from, to, t))
    }

    /// The room opens (`open`) or closes, from where it is.
    fn slide(&mut self, open: bool) {
        let to = if open { 1. } else { 0. };
        if self.reveal.1 != to {
            let (_, shown) = self.revealed();
            self.reveal = (shown, to, Instant::now());
        }
    }

    /// `editor` is in sight, and its banner says `content` (`None` — no suggestion).
    pub(in crate::plugins::ui::suggestions) fn update(
        &mut self,
        editor: EntityId,
        content: Option<Content>,
    ) {
        if self.editor != Some(editor) {
            // Another editor: its banner is there at once, as the editor is.
            let shown = if content.is_some() { 1. } else { 0. };
            self.editor = Some(editor);
            self.content = content;
            self.leaving = None;
            self.reveal = (shown, shown, Instant::now());
            return;
        }
        match content {
            Some(content) => {
                self.content = Some(content);
                self.leaving = None;
                self.slide(true);
            }
            None => {
                if let Some(content) = self.content.take() {
                    self.leaving = Some(motion::Leaving::new(content));
                    self.slide(false);
                }
            }
        }
    }

    /// What to draw now, asking for the next frame while the banner moves.
    pub(in crate::plugins::ui::suggestions) fn frame(&mut self, window: &Window) -> Option<Frame> {
        let (t, shown) = self.revealed();
        let (content, leaving) = match (&self.content, &self.leaving) {
            (Some(content), _) => (content.clone(), None),
            (None, Some(leaving)) if t < 1. => {
                (leaving.value.clone(), Some(leaving.progress(window)))
            }
            _ => {
                self.leaving = None;
                return None;
            }
        };
        if t < 1. {
            window.request_animation_frame();
        }
        Some(Frame {
            content,
            leaving,
            shown: (t < 1.).then_some(shown),
            height: self.height.clone(),
        })
    }
}
