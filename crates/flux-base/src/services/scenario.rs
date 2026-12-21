/// The scenario runs in the background (`FLUX_SCENARIO_BACKGROUND`): Flux doesn't make itself the
/// active app, so the keys the user types keep going to the app they work in (the harness doesn't
/// activate it either). The window still floats above the others and draws.
pub fn background() -> bool {
    std::env::var_os("FLUX_SCENARIO").is_some()
        && std::env::var_os("FLUX_SCENARIO_BACKGROUND").is_some_and(|value| !value.is_empty())
}
