//! The bindings of `wit/v0.12`, the current version of the plugin API.

wasmtime::component::bindgen!({
    path: "wit/v0.12",
    world: "plugin",
    additional_derives: [PartialEq],
});
