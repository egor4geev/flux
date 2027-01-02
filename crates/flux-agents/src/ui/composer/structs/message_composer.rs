use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{App, Bounds, Entity, Image, Pixels, Point, SharedString, Subscription, Window};

use crate::model::cards::Reply;
use crate::model::composer::{AgentTarget, Choice, Editing, EditorContext, Sent, Suggestions};
use crate::session::{AgentSession, Attachment};
use crate::ui::composer::{Chips, DraftKeeper, OpenMenu, Picker, PickerMenu, Taken};
use flux_base::motion;
use flux_base::prompt_input::PromptInput;
use flux_base::region_guard::Refusal;

pub struct Composer {
    pub(in crate::ui::composer) session: Entity<AgentSession>,
    pub(in crate::ui::composer) input: Entity<PromptInput>,
    /// The active editor's file and selection: a chip above the field, sent along as a mention.
    pub(in crate::ui::composer) editor_context: Option<EditorContext>,
    /// The chip was removed (or sent) for this context; it comes back when the context changes.
    pub(in crate::ui::composer) context_hidden: bool,
    /// What a plugin gave the session (part 10.3): chips, their text before the next message.
    pub(in crate::ui::composer) attachments: Vec<Attachment>,
    pub(in crate::ui::composer) images: Vec<Arc<Image>>,
    /// Why a picture wasn't attached; goes with the next change.
    pub(in crate::ui::composer) notice: Option<SharedString>,
    pub(in crate::ui::composer) prompt_analysis_task: Option<gpui::Task<()>>,
    pub(in crate::ui::composer) prompt_analysis: Option<(String, String)>,
    pub(in crate::ui::composer) suggestions: Option<Suggestions>,
    /// Where the token starts that the user closed the list for (Esc): it stays closed while the
    /// word is typed on.
    pub(in crate::ui::composer) dismissed: Option<usize>,
    /// The model picked in this session (its `id`), until the CLI reports the model anew.
    pub(in crate::ui::composer) model_choice: Option<Choice<Option<String>>>,
    pub(in crate::ui::composer) effort_choice: Option<Choice<Option<String>>>,
    pub(in crate::ui::composer) mode_choice: Option<Choice<String>>,
    pub(in crate::ui::composer) menu: Option<OpenMenu>,
    /// The menu that closed, fading out toward its chip without input; its bottom-left corner.
    pub(in crate::ui::composer) menu_leaving:
        Option<motion::Leaving<(Entity<PickerMenu>, Point<Pixels>)>>,
    /// The chips that went with a sent message, fading out as their row folds away; the row's
    /// height as last drawn.
    pub(in crate::ui::composer) chips_leaving: Option<motion::Leaving<Chips>>,
    pub(in crate::ui::composer) chips_height: Rc<Cell<f32>>,
    /// Where the card and the pickers were drawn: the list and the menus open above them.
    pub(in crate::ui) recall_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::ui::composer) card_bounds: Option<Bounds<Pixels>>,
    pub(in crate::ui::composer) picker_bounds: HashMap<Picker, Bounds<Pixels>>,
    /// `!` typed first in the empty field: what's typed is a shell command (part 10.2).
    pub(in crate::ui::composer) shell_mode: bool,
    /// Which of Stop and Send the corner showed when last drawn; when that changed, and what it
    /// showed before: the button that comes pops in.
    pub(in crate::ui::composer) buttons: Option<(bool, bool)>,
    pub(in crate::ui::composer) swapped: Option<(Instant, (bool, bool))>,
    /// The field was empty before the last change: a `!` typed into it starts shell mode.
    pub(in crate::ui::composer) was_empty: bool,
    /// A sent message being edited (part 10.2): sending continues the conversation from just
    /// before it.
    pub(in crate::ui::composer) editing: Option<Editing>,
    /// The field of a subagent's view: messages go to Claude for the agent.
    pub(in crate::ui::composer) agent: Option<AgentTarget>,
    /// The messages taken out of the queue that the agent hasn't let go yet.
    pub(in crate::ui::composer) taken: Vec<Taken>,
    /// Whose menu the press found open: a click on its own button closes it.
    pub(in crate::ui::composer) menu_pressed: Option<Picker>,
    /// What the agent does with a `!` command's output, when changed here.
    pub(in crate::ui::composer) shell_answer: Option<bool>,
    /// What a message answers while the agent waits; `None` — it is a message as any other.
    pub(in crate::ui::composer) reply: Option<Reply>,
    /// Why the country check blocks Claude, as the banner on top of the card says it; kept while
    /// the country is checked again after a block (part «Флаг страны»).
    pub(in crate::ui::composer) region_refusal: Option<Refusal>,
    /// The last messages sent from here, as they were written (part «Флаг страны»).
    pub(in crate::ui::composer) sent: Vec<Sent>,
    /// True while the progress strip is docked directly onto the top edge of the composer card.
    pub(in crate::ui::composer) docked_above: bool,
    /// When the chat's board is dismissed (`Placement::Hidden`), `Some(has_news)` shows the recall
    /// button in the composer footer with an optional blue news dot (part 1.6).
    pub(in crate::ui::composer) board_recall: Option<bool>,
    pub(in crate::ui::composer) on_show_board: Option<ShowBoardCallback>,
    /// Staged user annotations picked on the chat's board snapshot (part 4.1).
    pub(in crate::ui::composer) board_annotations: Vec<flux_board::BoardAnnotation>,
    pub(in crate::ui::composer) on_remove_annotation: Option<RemoveAnnotationCallback>,
    pub(in crate::ui::composer) on_annotations_sent: Option<AnnotationsSentCallback>,
    /// Keeps what is typed; none in a subagent's view.
    pub(in crate::ui::composer) draft: Option<DraftKeeper>,
    pub(in crate::ui::composer) _subscriptions: Vec<Subscription>,
}

/// Callback invoked when the user clicks the composer footer's "Board" recall button.
pub(crate) type ShowBoardCallback = Rc<dyn Fn(&mut Window, &mut App)>;
/// Callback invoked when the user clicks `×` on a staged board annotation chip.
pub(crate) type RemoveAnnotationCallback = Rc<dyn Fn(u64, &mut Window, &mut App)>;
/// Callback invoked after staged board annotations are explicitly sent to the chat.
pub(crate) type AnnotationsSentCallback = Rc<dyn Fn(&mut Window, &mut App)>;
