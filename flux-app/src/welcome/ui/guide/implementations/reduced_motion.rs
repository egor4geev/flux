/// Animations are off — the system's "Reduce motion" or Flux's own setting (`crate::base::motion`): the
/// guide's transitions and the pictures' shows jump to their end instead of moving.
pub fn reduce_motion() -> bool {
    !crate::base::motion::enabled()
}
