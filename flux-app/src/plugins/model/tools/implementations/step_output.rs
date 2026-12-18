use std::rc::Rc;

use flux_plugin::api::tools::ToolOutput as PluginOutput;

use crate::base::markdown;
use crate::plugins::model::tools::StepOutput;

impl StepOutput {
    pub(in crate::plugins::model::tools) fn of(output: &PluginOutput) -> Self {
        let excerpt = output
            .excerpt
            .as_deref()
            .filter(|excerpt| !excerpt.trim().is_empty())
            .map(|excerpt| Rc::new(markdown::parse(excerpt)));
        StepOutput {
            summary: output
                .summary
                .clone()
                .filter(|line| !line.trim().is_empty()),
            detail: output.detail.clone().filter(|line| !line.trim().is_empty()),
            excerpt,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_output_drops_empty_lines() {
        let output = PluginOutput {
            text: "ok".into(),
            error: false,
            summary: Some("Backend — 50 messages".into()),
            detail: Some("  ".into()),
            excerpt: Some("**Dima:** done".into()),
        };
        let step = StepOutput::of(&output);
        assert_eq!(step.summary.as_deref(), Some("Backend — 50 messages"));
        assert_eq!(step.detail, None);
        assert!(step.excerpt.is_some());
    }
}
