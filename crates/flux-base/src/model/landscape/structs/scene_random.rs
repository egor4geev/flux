/// The generator of a scene's details: the same seed gives the same mountains on every machine.
#[derive(Debug, Clone)]
pub(in crate::model::landscape) struct SceneRandom {
    pub state: u64,
}
