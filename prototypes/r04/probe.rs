//! Design-only probe in a disposable AI package. No credentials or adapter instance.
use super::*;

impl HttpAdapter {
    pub fn preflight(r: Request<'_>) -> Result<ResolvedReasoning, CallError> {
        r.preflight()?;
        let model = r.model;
        let choice = &r.generation.reasoning;
        let body = prepare::body(model, r)?;
        encode_body(&body)?;

        // Observe omission in the existing encoder. In production let that encoder
        // report its own decision, so the list of protocol fields stays private to it.
        if ["reasoning", "reasoning_effort", "thinking"]
            .iter()
            .any(|key| body.get(key).is_some())
        {
            model.resolve_reasoning(choice)
        } else {
            Ok(ResolvedReasoning::ProviderDefault)
        }
    }
}
