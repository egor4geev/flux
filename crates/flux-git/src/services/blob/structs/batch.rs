use std::io::BufReader;
use std::process::{Child, ChildStdin, ChildStdout};

pub(in crate::services::blob) struct Batch {
    pub(in crate::services::blob) child: Child,
    pub(in crate::services::blob) stdin: ChildStdin,
    pub(in crate::services::blob) stdout: BufReader<ChildStdout>,
}
