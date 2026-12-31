/// How long the program has been going since it last stood.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pace {
    /// It stands, or has never stood: everything is as it is.
    #[default]
    Settled,
    /// A moment: what was on the screen stays as if nothing had happened.
    Held,
    /// Long enough to be seen: what was on the screen is pale.
    Pale,
    /// It just runs: nothing is left of the last stop.
    Gone,
}
