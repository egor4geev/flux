use gpui::FocusHandle;

/// Why a layer goes back into gpui's slot.
pub(in crate::base::ui::dialog) enum Reattach {
    /// To show the next dialog.
    Next,
    /// For the exit of the last one: the ticket keeps the focus on what it was given back to.
    Exit(Option<FocusHandle>),
}
