use serde_json::json;

use crate::services::client::{CancelOnDrop, Phase, notification};

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        let Some(id) = self.id else {
            return;
        };
        let mut state = self.shared.state();
        if state.pending.remove(&id).is_some() && state.phase == Phase::Ready {
            self.shared
                .write(&notification("$/cancelRequest", json!({ "id": id })));
        }
    }
}
