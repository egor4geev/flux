//! The WIT bindings of the API 0.2, generated (`bindgen!`).

/// The bindings of the API 0.2: the exports of a 0.2 component, and the two interfaces that need
/// converting.
pub(crate) mod bindings {
    wasmtime::component::bindgen!({
        path: "wit/v0.2",
        world: "plugin",
    });
}
