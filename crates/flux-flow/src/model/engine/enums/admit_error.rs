use crate::model::WorkKind;

pub(in crate::model::engine) enum AdmitError {
    ConcurrencyLimit(WorkKind),
    ContextBusy,
}
