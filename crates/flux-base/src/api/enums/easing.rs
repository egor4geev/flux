//! The easings of a motion curve (`base::motion`).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    Linear,
    OutCubic,
    OutQuint,
    InOutCubic,
}
