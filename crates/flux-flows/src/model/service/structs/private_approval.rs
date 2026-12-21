/// A private run's approval on its way to its plugin.
pub(in crate::model::service) struct PrivateApproval {
    pub(in crate::model::service) plugin: String,
    pub(in crate::model::service) delivered: bool,
}
