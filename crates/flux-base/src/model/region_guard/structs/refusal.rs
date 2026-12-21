/// Why an agent doesn't go: the country on its list, or `None` — it couldn't be told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub country: Option<String>,
}
