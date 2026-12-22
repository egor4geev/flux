/// Captured stdout/stderr of a short-lived CLI subprocess.
pub(crate) struct CapturedOutput {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}
