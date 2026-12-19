/// A private run's approval on its way to its plugin.
pub(in crate::flows::model::service) struct PrivateApproval {
    pub(in crate::flows::model::service) plugin: String,
    pub(in crate::flows::model::service) delivered: bool,
}
