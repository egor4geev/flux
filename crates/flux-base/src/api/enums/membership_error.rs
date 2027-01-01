/// Only categories and HTTP status codes cross the UI boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MembershipError {
    InvalidEmail,
    InvalidAccessCode,
    InvalidOtp,
    UnknownAddress,
    WrongCode,
    TooManyRequests,
    Offline,
    Timeout,
    Server(u16),
    BadAnswer,
    BadSignature,
    UnsupportedVersion,
    Storage,
}
