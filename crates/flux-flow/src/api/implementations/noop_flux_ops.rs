use serde_json::Value;

use crate::api::{FluxOpRequest, FluxOpsHost, NoopFluxOps};

impl FluxOpsHost for NoopFluxOps {
    fn execute(&self, request: FluxOpRequest) -> Result<Value, String> {
        Ok(serde_json::json!({
            "ok": true,
            "node_id": request.node_id.as_str(),
        }))
    }
}
