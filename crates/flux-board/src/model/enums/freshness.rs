/// Relative age of the latest board update shown in the header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    JustNow,
    Seconds(u64),
    Minutes(u64),
}
