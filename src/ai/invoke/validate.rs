mod limits;
mod pairs;
use super::*;
use CallError::{InvalidInput as Invalid, Unsupported};
use std::collections::{HashMap, HashSet};

pub(super) struct Checks {
    pub tools: HashMap<String, jsonschema::Validator>,
    pub output: Option<jsonschema::Validator>,
    pub repairs: usize,
}

fn name(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

pub(super) fn options(
    model: &Model,
    ctx: &mut Context,
    opts: &CallOptions,
    streaming: bool,
    schema: Option<&Value>,
) -> Result<Checks, CallError> {
    if !(1..=3).contains(&opts.max_attempts)
        || [opts.timeout, opts.idle_timeout]
            .iter()
            .any(|t| t.is_zero() || *t > Duration::from_secs(86400))
    {
        return Err(Invalid);
    }
    let (checks, removals) = request(
        model,
        ctx,
        &opts.generation,
        streaming,
        schema,
        opts.pairing,
    )?;
    removals.apply(ctx)?;
    // Compare private reasoning with the final batch, never the original.
    for message in &mut ctx.messages {
        if let Message::Assistant(reply) = message {
            reply.restrict_reasoning(model);
        }
    }
    Ok(checks)
}

impl Request<'_> {
    /// Strictly check the borrowed input without preparing, recording, or sending it.
    ///
    /// Checks include model capabilities, content, tool metadata, schemas and
    /// call/result pairs. Only use trusted schemas. Compilation is synchronous,
    /// and the result is not cached. The actual call checks the input again.
    ///
    /// This grants no authority and does not check runtime options, adapter
    /// restrictions, encoded request size, credentials or provider limits.
    pub fn preflight(&self) -> Result<(), CallError> {
        request(
            self.model,
            self.context,
            self.generation,
            self.streaming,
            self.schema,
            Pairing::Strict,
        )
        .map(drop)
    }
}

fn request(
    model: &Model,
    ctx: &Context,
    g: &Generation,
    streaming: bool,
    schema: Option<&Value>,
    mode: Pairing,
) -> Result<(Checks, pairs::Removals), CallError> {
    let caps = model.capabilities();
    g.validate_numbers(model)?;
    if g.cache_key.as_ref().is_some_and(|k| k.trim().is_empty())
        || ctx.tools.len() > 128
        || (schema.is_some()
            && matches!(g.tool_choice, ToolChoice::Required | ToolChoice::Named(_)))
    {
        return Err(Invalid);
    }
    if (streaming && !caps.stream)
        || (schema.is_some() && !caps.structured_output)
        || (g.temperature.is_some() && !caps.temperature)
        || (!ctx.tools.is_empty() && !caps.tool_use)
    {
        return Err(Unsupported);
    }
    model.resolve_reasoning(&g.reasoning)?;
    content::check_content(model, ctx)?;
    limits::metadata(ctx, schema)?;
    let removals = pairs::plan(ctx, mode, caps.tool_use)?;
    let mut tools = HashMap::new();
    for t in &ctx.tools {
        if !name(&t.name) || t.parameters["type"] != "object" || tools.contains_key(&t.name) {
            return Err(Invalid);
        }
        tools.insert(t.name.clone(), validator(&t.parameters)?);
    }
    match &g.tool_choice {
        ToolChoice::Named(n) if !tools.contains_key(n) => return Err(Invalid),
        ToolChoice::Required if tools.is_empty() => return Err(Invalid),
        _ => {}
    }
    let output = schema.map(validator).transpose()?;
    let checks = Checks {
        tools,
        output,
        repairs: removals.count(),
    };
    Ok((checks, removals))
}

fn validator(schema: &Value) -> Result<jsonschema::Validator, CallError> {
    jsonschema::validator_for(schema).map_err(|_| Invalid)
}
