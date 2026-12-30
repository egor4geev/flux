use std::time::Duration;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CodeSent {
    pub email_hint: String,
    pub expires_in: Duration,
}
