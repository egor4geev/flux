use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use flux_board::Deck;

use crate::model::progress::{
    BoardHint, ProgressOverride, ProgressQuestion, ProgressState, StepState, StripLayout,
};
use crate::ui::progress::{
    ActionCallback, AnswerCallback, BoardCallback, ProgressBarState, StepCallback,
};
use flux_base::motion::Disclosure;

const INITIAL_WIDTH: f32 = 720.;

impl Default for ProgressBarState {
    fn default() -> Self {
        Self {
            model: ProgressState::default(),
            board: BoardHint::none(),
            disclosure: Disclosure::default(),
            width: Rc::new(Cell::new(INITIAL_WIDTH)),
            on_show_board: None,
            on_return_to_chat: None,
            on_answer_custom: None,
            on_custom_action: None,
            on_step_click: None,
        }
    }
}

impl ProgressBarState {
    /// Pushes explicit progress data (from an MCP `show_progress` tool or board).
    pub fn set_progress(&mut self, next: ProgressOverride, fresh: bool) {
        self.model.set_override(next, fresh, Instant::now());
    }

    /// Updates a single named step in the active explicit progress state.
    pub fn update_step(
        &mut self,
        name: &str,
        state: Option<StepState>,
        note: Option<Option<String>>,
    ) {
        self.model.update_step(name, state, note, Instant::now());
    }

    /// Sets or clears a board/MCP question in the strip.
    pub fn set_question(&mut self, question: Option<ProgressQuestion>) {
        let had_question = self
            .model
            .override_data
            .as_ref()
            .and_then(|d| d.question.as_ref())
            .is_some();
        let clearing = question.is_none();
        self.model.set_question(question, Instant::now());
        if clearing && had_question {
            self.model.set_expanded(false);
        }
    }

    /// Clears explicit progress overrides and collapses the drawer.
    pub fn clear_progress(&mut self) {
        self.model.clear_override();
    }

    pub(crate) fn is_narrow(&self) -> bool {
        StripLayout::for_width(self.width.get()) != StripLayout::Wide
    }

    /// The strip shows the session's question `id` now ([`ProgressState::follow_question`]); the
    /// drawer moves as under a click.
    pub(crate) fn follow_question(&mut self, id: Option<&str>, fits: bool) {
        let was = self.model.is_expanded();
        self.model.follow_question(id, fits);
        let open = self.model.is_expanded();
        if open != was {
            self.disclosure.toggled((), open);
        }
    }

    /// Updates board visibility/news state directly from a [`Deck`].
    pub fn sync_deck(&mut self, deck: &Deck) {
        self.board = BoardHint::from_deck(deck);
    }

    /// Sets the board state hint explicitly (useful for tests or boardless chats).
    pub fn set_board_hint(&mut self, board: BoardHint) {
        self.board = board;
    }

    /// Registers callbacks for opening a hidden board ("Show on board") and returning from a
    /// full-screen board ("Back to chat").
    pub fn set_board_callbacks(
        &mut self,
        on_show_board: Option<BoardCallback>,
        on_return_to_chat: Option<BoardCallback>,
    ) {
        self.on_show_board = on_show_board;
        self.on_return_to_chat = on_return_to_chat;
    }

    /// Registers the callback invoked when the user answers a custom board/MCP question.
    pub fn set_answer_callback(&mut self, callback: Option<AnswerCallback>) {
        self.on_answer_custom = callback;
    }

    /// Registers the callback invoked when the user clicks a custom strip action button.
    pub fn set_action_callback(&mut self, callback: Option<ActionCallback>) {
        self.on_custom_action = callback;
    }

    /// Registers the callback invoked when the user clicks a step row carrying a `target` anchor.
    pub fn set_step_callback(&mut self, callback: Option<StepCallback>) {
        self.on_step_click = callback;
    }
}
