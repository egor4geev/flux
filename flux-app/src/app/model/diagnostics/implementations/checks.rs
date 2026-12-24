use crate::app::model::diagnostics::Checks;

impl Checks {
    /// A new round; its number goes with the answers.
    pub(crate) fn begin(&mut self) -> u64 {
        self.round += 1;
        self.asking_git = true;
        self.round
    }

    /// The answer of `git --version`; one of an earlier round changes nothing.
    pub(crate) fn heard_git(&mut self, round: u64, output: Result<String, String>) {
        if round == self.round {
            self.asking_git = false;
            self.git = Some(output.map(|text| version(&text)));
        }
    }

    /// Git's version once asked, and whether it is being asked.
    pub(crate) fn git(&self) -> (Option<&Result<String, String>>, bool) {
        (self.git.as_ref(), self.asking_git)
    }
}

/// "git version 2.51.0 (Apple Git-155)" — "2.51.0".
fn version(output: &str) -> String {
    let text = output.trim();
    text.strip_prefix("git version")
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or(text)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_of_an_earlier_round_is_dropped() {
        let mut checks = Checks::default();
        assert_eq!(checks.git(), (None, false));
        let first = checks.begin();
        let second = checks.begin();
        checks.heard_git(first, Err("not found".to_string()));
        assert_eq!(checks.git(), (None, true));
        checks.heard_git(
            second,
            Ok("git version 2.51.0 (Apple Git-155)\n".to_string()),
        );
        assert_eq!(checks.git(), (Some(&Ok("2.51.0".to_string())), false));
        // While a new round asks, the page keeps what it knew.
        checks.begin();
        assert_eq!(checks.git(), (Some(&Ok("2.51.0".to_string())), true));
    }

    #[test]
    fn a_version_is_the_number_alone() {
        assert_eq!(version("git version 2.47.1.windows.2"), "2.47.1.windows.2");
        assert_eq!(version("something else"), "something else");
    }
}
