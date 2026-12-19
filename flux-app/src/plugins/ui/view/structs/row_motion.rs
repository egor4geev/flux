/// A drawn row's motion: how open its chevron is (0 → 1, turning after the user toggled it) and how
/// far it has unfolded (1 in place) — [`Disclosure::chevron`](crate::base::motion::Disclosure::chevron), [`Disclosure::unfold`](crate::base::motion::Disclosure::unfold), a row that
/// came ([`Arrival`](crate::plugins::model::view::Arrival)).
#[derive(Clone, Copy)]
pub(in crate::plugins::ui::view) struct RowMotion {
    pub(in crate::plugins::ui::view) chevron: f32,
    pub(in crate::plugins::ui::view) unfold: f32,
    /// A card come from another column: the side it slides in from ([`Arrival::side`](crate::plugins::model::view::Arrival::side)) and how far
    /// it has come (0 → 1, overshooting on the way).
    pub(in crate::plugins::ui::view) slide: Option<(f32, f32)>,
}
