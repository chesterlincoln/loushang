//! Decode one usage update. Gross input and cache hits can arrive in either order.
use super::*;

#[derive(Clone, Copy, Default)]
pub(super) struct InputCounts {
    gross: Option<u64>,
    cached: Option<u64>,
}

impl InputCounts {
    fn update(&mut self, gross: Option<u64>, cached: Option<u64>) -> Result<Usage> {
        if gross.is_none() && cached.is_none() {
            return Ok(Usage::default());
        }
        self.gross = gross.or(self.gross);
        self.cached = cached.or(self.cached);
        let input = self
            .gross
            .map(|n| n.checked_sub(self.cached.unwrap_or(0)).ok_or(Invalid))
            .transpose()?;
        Ok(Usage {
            input,
            cache_read: cached,
            ..Usage::default()
        })
    }
}

fn count(v: &Value) -> Result<Option<u64>> {
    if v.is_null() {
        return Ok(None);
    }
    Ok(Some(v.as_u64().ok_or(Invalid)?))
}

fn validate_bins(cache: &Value) -> Result {
    if !cache.is_null() {
        let bins = ["ephemeral_5m_input_tokens", "ephemeral_1h_input_tokens"];
        fields(cache, &bins)?;
        for bin in bins {
            count(&cache[bin])?;
        }
    }
    Ok(())
}

fn messages(v: &Value) -> Result<Usage> {
    fields(
        v,
        &[
            "input_tokens",
            "output_tokens",
            "cache_read_input_tokens",
            "cache_creation_input_tokens",
            "cache_creation",
        ],
    )?;
    validate_bins(&v["cache_creation"])?;
    Ok(Usage {
        input: count(&v["input_tokens"])?,
        cache_read: count(&v["cache_read_input_tokens"])?,
        cache_write: count(&v["cache_creation_input_tokens"])?,
        output: count(&v["output_tokens"])?,
        ..Usage::default()
    })
}

fn cache_hits(detail: &Value, alias: &Value) -> Result<Option<u64>> {
    match (count(detail)?, count(alias)?) {
        (Some(x), Some(y)) if x != y => Err(Invalid),
        (x, y) => Ok(x.or(y)),
    }
}

struct Keys {
    input: &'static str,
    output: &'static str,
    details: &'static str,
    out_details: &'static str,
}

const CHAT: Keys = Keys {
    input: "prompt_tokens",
    output: "completion_tokens",
    details: "prompt_tokens_details",
    out_details: "completion_tokens_details",
};
const RESPONSES: Keys = Keys {
    input: "input_tokens",
    output: "output_tokens",
    details: "input_tokens_details",
    out_details: "output_tokens_details",
};

impl Keys {
    fn validate(&self, v: &Value) -> Result {
        fields(
            v,
            &[
                self.input,
                self.output,
                self.details,
                self.out_details,
                "total_tokens",
                "prompt_cache_hit_tokens",
            ],
        )?;
        for (key, counter) in [
            (self.details, "cached_tokens"),
            (self.out_details, "reasoning_tokens"),
        ] {
            if !v[key].is_null() {
                fields(&v[key], &[counter])?;
            }
        }
        Ok(())
    }

    fn decode(&self, v: &Value, counts: &mut InputCounts) -> Result<Usage> {
        self.validate(v)?;
        let gross = count(&v[self.input])?;
        let cached = cache_hits(
            &v[self.details]["cached_tokens"],
            &v["prompt_cache_hit_tokens"],
        )?;
        let mut usage = counts.update(gross, cached)?;
        usage.output = count(&v[self.output])?;
        usage.reasoning = count(&v[self.out_details]["reasoning_tokens"])?;
        usage.total = count(&v["total_tokens"])?;
        if usage != Usage::default() {
            usage.cache_write = Some(0);
        }
        Ok(usage)
    }
}

fn decode(api: Protocol, v: &Value, next: &mut InputCounts) -> Result<Usage> {
    match api {
        Anthropic => messages(v),
        Chat => CHAT.decode(v, next),
        Responses => RESPONSES.decode(v, next),
    }
}

impl Decoder<'_> {
    pub(super) async fn usage(&mut self, v: &Value) -> Result {
        if v.is_null() {
            return Ok(());
        }
        let mut next = self.counts;
        let update = decode(self.api, v, &mut next)?;
        if update != Usage::default() {
            self.out.emit(Part::Usage(update)).await?;
            self.counts = next;
        }
        Ok(())
    }
}
