//! The bindings of `wit/v0.11`, the current version of the plugin API.

wasmtime::component::bindgen!({
    path: "wit/v0.11",
    world: "plugin",
    additional_derives: [PartialEq],
});
