/// A time of day a landscape is painted in: [`LandscapeTime`](crate::settings::LandscapeTime) with
/// "by the clock" already looked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DayPeriod {
    Morning,
    Day,
    Evening,
    Night,
}
