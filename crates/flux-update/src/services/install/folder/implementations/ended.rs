use crate::services::install::folder::Ended;

impl Ended {
    /// Its line in the update's log.
    pub(crate) fn line(self, pid: u32) -> String {
        match self {
            Ended::Exited(after) => format!("pid {pid} exited after {:.1} s", after.as_secs_f64()),
            Ended::Terminated(after) => format!(
                "pid {pid} still running after {:.1} s: terminated",
                after.as_secs_f64()
            ),
            Ended::Running(after) => format!(
                "pid {pid} still running after {:.1} s, couldn't be terminated: going on",
                after.as_secs_f64()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn log_lines_of_the_wait() {
        let after = Duration::from_millis(1234);
        assert_eq!(Ended::Exited(after).line(42), "pid 42 exited after 1.2 s");
        assert_eq!(
            Ended::Terminated(Duration::from_secs(20)).line(42),
            "pid 42 still running after 20.0 s: terminated"
        );
        assert_eq!(
            Ended::Running(Duration::from_secs(20)).line(42),
            "pid 42 still running after 20.0 s, couldn't be terminated: going on"
        );
    }
}
