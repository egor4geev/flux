//! Which API version a component was built for, by the names of its imports.

/// The API version a component was built for, by the names of its imports
/// (`flux:plugin/log@0.2.0` → "0.2"); none when it imports nothing of the API.
pub(crate) fn built_for(
    component: &wasmtime::component::Component,
    engine: &wasmtime::Engine,
) -> Option<String> {
    component
        .component_type()
        .imports(engine)
        .find_map(|(name, _)| api_of_import(name))
}

/// "flux:plugin/log@0.2.0" → "0.2"; none for an import of something else (WASI).
fn api_of_import(name: &str) -> Option<String> {
    let rest = name.strip_prefix("flux:plugin/")?;
    let (_, version) = rest.split_once('@')?;
    let mut parts = version.split('.');
    let major = parts.next()?;
    let minor = parts.next()?;
    Some(format!("{major}.{minor}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_api_of_an_import() {
        assert_eq!(
            api_of_import("flux:plugin/log@0.2.0").as_deref(),
            Some("0.2")
        );
        assert_eq!(
            api_of_import("flux:plugin/ui@0.3.1").as_deref(),
            Some("0.3")
        );
        assert_eq!(api_of_import("wasi:cli/stdout@0.2.6"), None);
        assert_eq!(api_of_import("flux:plugin/log"), None);
    }
}
