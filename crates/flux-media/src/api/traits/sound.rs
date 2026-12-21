/// A player that can be paused by another sound.
pub trait Sound: Send + Sync {
    /// Another sound took over: pause (and tell the app through `on_change`).
    fn pause_for_another(&self);
}
