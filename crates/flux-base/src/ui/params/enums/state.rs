use gpui::Entity;

use crate::ui::params::{Field, ListField, RowState, SecretField};

/// What a row remembers while it is drawn.
pub(in crate::ui::params) enum State {
    Choice(Entity<RowState>),
    Typed(Entity<Field>),
    List(Entity<ListField>),
    Secret(Entity<SecretField>),
}
