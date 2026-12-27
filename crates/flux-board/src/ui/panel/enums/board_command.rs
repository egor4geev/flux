use crate::{Placement, PlacementPreference, StretchTarget};

/// User interaction emitted by the board UI for the owning chat view to apply to its `Deck`.
#[derive(Clone, Debug, PartialEq)]
pub enum BoardCommand {
    Select(String),
    Place(Placement),
    SetPreference(PlacementPreference),
    ToggleAutoOpen,
    ToggleFull,
    Collapse,
    Tuck,
    Dismiss,
    Open,
    Remove(String),
    BeginSave(String),
    SetSaveScope(bool),
    ConfirmSave,
    CancelSave,
    ToggleMenu,
    CloseMenu,
    OpenMenuAt { x: f32, y: f32 },
    StartSplit { vertical: bool },
    StartStretch { start_x: f32, start_y: f32 },
    StartFling { start_x: f32 },
    CommitStretch(StretchTarget),
    ToggleAnnotate,
    CancelAnnotate,
    PickAnnotationSpot { x: f32, y: f32 },
    CancelAnnotationDraft,
    CommitAnnotationDraft,
    RemoveAnnotation(u64),
}
