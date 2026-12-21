pub(in crate::model::quota) enum LimitCheck {
    Allowed,
    Exhausted { resets_at_unix: Option<u64> },
}
