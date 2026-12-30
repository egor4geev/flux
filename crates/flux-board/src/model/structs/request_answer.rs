use crate::ApprovedGet;

/// What a user's decision about the current request leads to.
#[derive(Default)]
pub struct RequestAnswer {
    pub approved: Option<ApprovedGet>,
    /// A site the user has just allowed for good.
    pub new_site: Option<String>,
    /// Page ids to answer with nothing: the denied request and those waiting for the same site.
    pub refused: Vec<u32>,
}
