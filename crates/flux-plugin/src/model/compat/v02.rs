//! Plugins built for the API 0.2 (`wit/v0.2`): their bindings, the two interfaces whose types
//! grew, and the exports called through the 0.2 bindings.

/// The code, by purpose: the bindings, the linker, the interfaces converted, the exports.
mod implementations {
    pub(super) mod converted_interfaces;
    pub(super) mod exports;
    pub(super) mod linking;
    pub(super) mod wit_bindings;
}

pub(crate) use implementations::exports::command_context;
pub(crate) use implementations::exports::event;
pub(crate) use implementations::linking::API;
pub(crate) use implementations::linking::add_to_linker;

pub(crate) use implementations::wit_bindings::bindings;
