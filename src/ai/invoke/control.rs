use super::{CallError, Model, Reasoning};

/// A catalog decision. The chosen adapter must still support its encoding.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResolvedReasoning {
    /// No explicit level or switch is requested.
    ProviderDefault,
    Disabled,
    /// None requests a native switch without imposing a strength.
    Enabled {
        effort: Option<String>,
    },
}
impl Model {
    /// Resolve against this binding only. Does not authenticate or contact a service.
    pub fn resolve_reasoning(&self, request: &Reasoning) -> Result<ResolvedReasoning, CallError> {
        use ResolvedReasoning::{Disabled, Enabled, ProviderDefault};
        let c = self.capabilities();
        if !c.reasoning && !matches!(request, Reasoning::Default) {
            return Err(CallError::Unsupported);
        }
        let levels = &c.reasoning_efforts;
        let default = self.defaults().reasoning_effort.as_ref();
        let value = match request {
            Reasoning::Default => match default {
                None => return Ok(ProviderDefault),
                Some(level) => level.as_str(),
            },
            Reasoning::Disabled => "none",
            Reasoning::Effort(e) if levels.contains(e) => e,
            Reasoning::Effort(_) => return Err(CallError::Unsupported),
            Reasoning::Enabled => {
                return Ok(Enabled {
                    effort: default
                        .filter(|s| s.as_str() != "none")
                        .or_else(|| {
                            let mut active = levels.iter().filter(|s| s.as_str() != "none");
                            let candidate = active.next()?;
                            active.next().is_none().then_some(candidate)
                        })
                        .cloned(),
                });
            }
        };
        if value != "none" {
            return Ok(Enabled {
                effort: Some(value.into()),
            });
        }
        if !c.reasoning_required
            && (c.reasoning_requirement() == Some(false) || levels.iter().any(|s| s == "none"))
        {
            Ok(Disabled)
        } else {
            Err(CallError::Unsupported)
        }
    }
}
