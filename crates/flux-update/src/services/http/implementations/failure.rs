use crate::services::http::Failure;

impl Failure {
    pub(in crate::services::http) fn server(message: String) -> Failure {
        Failure {
            offline: false,
            message,
        }
    }
}
