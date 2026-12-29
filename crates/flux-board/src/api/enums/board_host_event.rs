use crate::Placement;
use crate::api::{BoardNetworkAction, BoardPoint, SurfaceGeometry};

/// Events emitted by a chat's board view to the workspace native-page host.
#[derive(Clone, Debug, PartialEq)]
pub enum BoardHostEvent {
    /// A physical click on the protected screenshot, never an event from the page.
    Inspect { revision: u64, x: f32, y: f32 },
    /// Fired whenever `board_id`, `revision`, `placement`, `rect`, `live_wanted`, or `page_ready`
    /// changes.
    SurfaceChanged(SurfaceGeometry),
    /// Placement changed via gesture, button, menu, shortcut, or agent attention.
    PlacementChanged {
        placement: Placement,
        board_id: Option<String>,
    },
    /// Active board tab or revision changed.
    ActiveBoardChanged {
        board_id: Option<String>,
        revision: u64,
    },
    /// The board requests a fresh PNG snapshot (before collapsing, on occlusion, or tab switch).
    SnapshotRequested {
        board_id: String,
        revision: u64,
        width: u32,
        height: u32,
    },
    /// The user explicitly requested a gallery save. Only the host can confirm it.
    SaveRequested {
        board_id: String,
        title: String,
        shared: bool,
    },
    /// The user removed a page from the board.
    BoardRemoved { board_id: String },
    /// Highlight a selector on the active page (`Command::Point`).
    PointRequested(BoardPoint),
    /// The user answered a board question from the progress strip.
    QuestionAnswered { id: String, choice: usize },
    /// The user interacted with the board's inline network permission controls.
    Network(BoardNetworkAction),
}
