//! Model classes of Agent blocks (Automations): «Fast» and «Strong» instead of a model id. A
//! router picks the agent only when the run gets there, so a block after it can't name one of the
//! agent's models — it names a class, and the step starts on that agent's model of the class.

/// The structs, one per file.
mod structs {
    pub(super) mod step_model;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod resolution;
}

pub(crate) use implementations::resolution::{
    MODEL_FAST, MODEL_STRONG, class_label, is_model_class, resolve_step_model, router_upstream,
};
pub(crate) use structs::step_model::StepModel;
