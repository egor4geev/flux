use crate::model::types::{Effort, EffortOption};

impl Effort {
    pub const ALL: [Effort; 5] = [
        Effort::Low,
        Effort::Medium,
        Effort::High,
        Effort::XHigh,
        Effort::Max,
    ];

    pub fn wire(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::XHigh => "xhigh",
            Effort::Max => "max",
        }
    }

    pub fn from_wire(name: &str) -> Option<Self> {
        Effort::ALL.into_iter().find(|effort| effort.wire() == name)
    }

    pub fn to_option(self) -> EffortOption {
        let name = match self {
            Effort::Low => "Low",
            Effort::Medium => "Medium",
            Effort::High => "High",
            Effort::XHigh => "Extra high",
            Effort::Max => "Max",
        };
        EffortOption {
            id: self.wire().to_string(),
            name: name.to_string(),
        }
    }
}
