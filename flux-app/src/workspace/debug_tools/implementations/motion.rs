use flux_dap::Step;
use gpui::AsyncWindowContext;

use crate::workspace::debug_tools::Motion;
use crate::workspace::run_tools::Call;

impl Motion {
    pub(super) async fn asked(call: &Call, cx: &mut AsyncWindowContext) -> Result<Self, String> {
        Ok(match call.input["action"].as_str().unwrap_or_default() {
            "continue" => Self::Continue,
            "step_over" => Self::Step(Step::Over),
            "step_into" => Self::Step(Step::Into),
            "step_out" => Self::Step(Step::Out),
            "run_to" => {
                let (path, line) = call.line_of_code(cx).await?;
                Self::RunTo(path, line)
            }
            "pause" => Self::Pause,
            "wait" => Self::Wait,
            _ => {
                return Err(
                    "Supply action: continue, step_over, step_into, step_out, run_to, \
                     pause or wait."
                        .into(),
                );
            }
        })
    }
}
