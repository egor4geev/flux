use crate::model::security::ApprovalReason;

impl ApprovalReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NodePolicy => "approval required by node settings",
            Self::AutonomyNotConfirmed => "full autonomy is not confirmed on this flow",
            Self::ForeignTextWithCodeWrite => {
                "foreign text entered a code-writing run: human approval is required"
            }
            Self::ForeignTextCrossTarget => {
                "foreign text rule: autonomous reply is restricted to the triggering chat or task"
            }
            Self::ForeignTextUnknownTarget => {
                "foreign text rule: destination target could not be matched to the triggering event"
            }
        }
    }
}
