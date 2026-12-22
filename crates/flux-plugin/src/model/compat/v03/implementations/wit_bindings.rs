//! The WIT bindings of the API 0.3, generated (`bindgen!`).

/// The bindings of the API 0.3: the exports of a 0.3 component, and the interfaces that need
/// converting (`ui`, `picker`, `claude`).
pub(crate) mod bindings {
    wasmtime::component::bindgen!({
        path: "wit/v0.3",
        world: "plugin",
    });
}
